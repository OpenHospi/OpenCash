// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::collections::HashMap;

use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::encryption::{self, KeyError};
use crate::models::{
    AccountId, AuditAction, AuditRecord, BankAccount, BankLine, BankLineId, BookingKind, Categories, Draft, DraftLine,
    LedgerPolicy, User, UserId, VerenigingId, typed_iban,
};
use opencash_money::Cents;

super::id! {
    /// Identifies a recurring booking.
    RecurringBookingId
}

/// How often a recurring booking comes back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum Interval {
    Monthly,
    Quarterly,
    Yearly,
}

impl Interval {
    fn months(self) -> i64 {
        match self {
            Self::Monthly => 1,
            Self::Quarterly => 3,
            Self::Yearly => 12,
        }
    }
}

/// How many days a bank line's date may lie before or after the due date and still match.
// NOTE: decision of 2026-12-18 on #604: a due booking matches a bank line as a document does
// (#344): the same amount, the template's counterparty IBAN when it has one, within 7 days.
pub const MATCH_DAYS: i64 = 7;

/// A booking form the penningmeester repeats (#604). OpenCash proposes it in Te verwerken on each
/// due date until its end date; it never posts itself.
#[model(table = "recurring_bookings")]
pub struct RecurringBooking {
    pub id: RecurringBookingId,
    #[default]
    pub vereniging_id: VerenigingId,
    /// The booking form as JSON, encrypted as record `recurring_bookings/<id>/form`.
    pub form: Vec<u8>,
    /// The counterparty's IBAN, encrypted as record `recurring_bookings/<id>/iban`.
    pub iban: Option<Vec<u8>>,
    pub iban_index: Option<Vec<u8>>,
    /// The kas or bank account of a Geld uit or Geld in.
    pub account_id: Option<AccountId>,
    /// What the booking changes that account by, signed as a bank line's amount.
    pub cents: Option<Cents>,
    pub interval: Interval,
    pub starts_on: Date,
    /// The date of the next booking OpenCash proposes.
    pub next_on: Date,
    pub ends_on: Option<Date>,
    pub created_by: UserId,
    #[default]
    pub created_at: Timestamp,
}

/// A booking form to repeat, with how often, until when, and the IBAN its bank line comes from.
#[laravel::input]
#[validate(authenticated)]
pub struct Template {
    #[validate(required.message("required"), invalid = "required")]
    pub kind: BookingKind,
    /// The date of the first booking.
    #[validate(required.message("required"), invalid = "date")]
    pub date: Date,
    #[validate(required.message("required"), max_length(500).message("descriptionLength"))]
    pub description: String,
    pub from: Option<AccountId>,
    pub to: Option<AccountId>,
    #[validate(min_value(1).message("amount"))]
    pub cents: Option<i64>,
    #[validate(max_items(100).message("tooManyLines"))]
    #[serde(default)]
    pub lines: Vec<DraftLine>,
    #[validate(max_length(500).message("descriptionLength"))]
    pub reason: Option<String>,
    #[validate(required.message("required"), invalid = "required")]
    pub interval: Interval,
    #[validate(invalid = "date")]
    pub ends_on: Option<Date>,
    #[validate(max_length(42).message("iban"))]
    pub iban: Option<String>,
}

impl RecurringBooking {
    /// Saves a template of `actor`'s vereniging, after checking that its first booking would post.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, the validation errors of
    /// [`Draft::booking`] and [`Booking::entry`](crate::models::Booking::entry) for the first date
    /// (a closed boekjaar among them), a validation error on `ends_on` before the first date and on
    /// `iban` for an IBAN that fails its check, and a [`KeyError`].
    pub async fn make(actor: &User, template: Template, source: &str) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let (starts_on, interval, ends_on) = (template.date, template.interval, template.ends_on);
        if ends_on.is_some_and(|end| end < starts_on) {
            invalid!(ends_on => "endsBeforeStart");
        }
        let iban = match template
            .iban
            .as_deref()
            .map(str::trim)
            .filter(|typed| !typed.is_empty())
        {
            Some(typed) => match typed_iban(typed) {
                Some(iban) => Some(iban.as_str().to_owned()),
                None => invalid!(iban => "iban"),
            },
            None => None,
        };
        let draft = Draft {
            kind: template.kind,
            date: Some(starts_on),
            description: Some(template.description),
            from: template.from,
            to: template.to,
            cents: template.cents,
            lines: template.lines,
            reason: template.reason,
        };
        let form = serde_json::to_vec(&draft)?;
        let booking = draft.booking(starts_on)?;
        let (account_id, cents) = match booking.kind {
            BookingKind::Uit | BookingKind::In => {
                let total = booking
                    .lines
                    .iter()
                    .try_fold(0_i64, |sum, line| sum.checked_add(line.cents.unwrap_or(0)))
                    .or_abort(422)?;
                let signed = if booking.kind == BookingKind::Uit {
                    -total
                } else {
                    total
                };
                (booking.from, Some(signed))
            }
            BookingKind::Overboeking | BookingKind::Memoriaal => (None, None),
        };
        booking.entry(vereniging, Categories::OfKind).await?;

        // The id comes first, because it is bound into the ciphertexts.
        let id = db::query!("SELECT nextval('recurring_bookings_id_seq')")
            .scalar::<RecurringBookingId>()
            .await?
            .or_abort(500)?;
        let (iban, iban_index) = match iban {
            Some(iban) => (
                Some(
                    encryption::encrypt(
                        vereniging,
                        &encryption::record("recurring_bookings", id, "iban"),
                        iban.as_bytes(),
                    )
                    .await?,
                ),
                Some(BankLine::index_of_counterparty(vereniging, &iban).await?),
            ),
            None => (None, None),
        };
        let recurring = create!(Self {
            id,
            vereniging_id: vereniging,
            form: encryption::encrypt(vereniging, &encryption::record("recurring_bookings", id, "form"), &form).await?,
            iban,
            iban_index,
            account_id,
            cents: cents.map(Cents::new).transpose()?,
            interval,
            starts_on,
            next_on: starts_on,
            ends_on,
            created_by: actor.id,
        })
        .await?;
        AuditRecord::write(
            Some(actor.id),
            AuditAction::RecurringBookingCreated,
            id.into(),
            Some(source),
        )
        .await?;

        Ok(recurring)
    }

    /// Finds a template of `actor`'s vereniging and locks it.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and a `404` for a template of another
    /// vereniging.
    pub async fn of(actor: &User, id: RecurringBookingId) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::id.eq(id))
            .lock_for_update()
            .first_or_fail()
            .await
    }

    /// Lists the templates of `actor`'s vereniging by their next date.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester.
    pub async fn listed(actor: &User) -> laravel::Result<Vec<Self>> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id))
            .order_by(Self::next_on)
            .order_by(Self::id)
            .get()
            .await
    }

    /// Lists the templates of `vereniging` whose next booking is due on or before `today`.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn due(vereniging: VerenigingId, today: Date) -> laravel::Result<Vec<Self>> {
        let due = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::next_on.le(today))
            .order_by(Self::next_on)
            .order_by(Self::id)
            .get()
            .await?;

        Ok(due.into_iter().filter(Self::running).collect())
    }

    /// Finds, for each waiting bank line, the running template whose next booking it pays: on the
    /// template's kas or bank account, of its amount, from its IBAN when it has one, and dated
    /// within [`MATCH_DAYS`] of its next date.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn matching(
        vereniging: VerenigingId,
        waiting: &[BankLine],
    ) -> laravel::Result<HashMap<BankLineId, Self>> {
        let ledger: HashMap<_, AccountId> = BankAccount::of(vereniging)
            .await?
            .into_iter()
            .map(|bank| (bank.id, bank.account_id))
            .collect();
        let mut templates: Vec<Self> = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::account_id.is_not_null())
            .order_by(Self::next_on)
            .order_by(Self::id)
            .get()
            .await?
            .into_iter()
            .filter(Self::running)
            .collect();
        let mut matches = HashMap::new();
        for line in waiting {
            let account = ledger.get(&line.bank_account_id).copied();
            let found = templates.iter().position(|template| {
                template.account_id == account && template.cents == Some(line.cents) && template.pays(line)
            });
            // One line per template, so two rents in one month do not both point at the same.
            if let Some(index) = found {
                matches.insert(line.id, templates.swap_remove(index));
            }
        }

        Ok(matches)
    }

    /// Whether `line` lies within [`MATCH_DAYS`] of the next date and comes from the template's
    /// IBAN, when it has one; the account and amount are checked by the caller.
    #[must_use]
    pub fn pays(&self, line: &BankLine) -> bool {
        let window = MATCH_DAYS.days();
        let near = self
            .next_on
            .checked_sub(window)
            .is_ok_and(|first| line.booked_on >= first)
            && self
                .next_on
                .checked_add(window)
                .is_ok_and(|last| line.booked_on <= last);
        let from = match &self.iban_index {
            Some(index) => line.counterparty_index.as_ref() == Some(index),
            None => true,
        };

        near && from
    }

    /// Whether the template still has a booking to propose.
    #[must_use]
    pub fn running(&self) -> bool {
        self.ends_on.is_none_or(|end| self.next_on <= end)
    }

    /// Moves the next date one interval on, after its booking was posted or skipped. The dates
    /// count from the first one, so a booking on the 31st stays at the end of shorter months.
    ///
    /// # Errors
    ///
    /// Returns a `422` when the template has no booking left, and the database's error.
    pub async fn advance(&mut self) -> laravel::Result<()> {
        self.running().then_some(()).or_abort(422)?;
        let step = self.interval.months();
        let months = i64::from(self.next_on.year() - self.starts_on.year()) * 12
            + i64::from(self.next_on.month() - self.starts_on.month());
        let next_on = self
            .starts_on
            .checked_add((months / step + 1).saturating_mul(step).months())?;
        update!(self { next_on }).await.map(drop)
    }

    /// Skips the next booking without posting it.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`RecurringBooking::advance`].
    pub async fn skip(&mut self, actor: &User, source: &str) -> laravel::Result<()> {
        self.advance().await?;
        AuditRecord::write(
            Some(actor.id),
            AuditAction::RecurringBookingSkipped,
            self.id.into(),
            Some(source),
        )
        .await
    }

    /// Stops the template; the bookings it proposed and the penningmeester posted stay.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn stop(self, actor: &User, source: &str) -> laravel::Result<()> {
        Self::query()
            .filter(Self::vereniging_id.eq(self.vereniging_id) & Self::id.eq(self.id))
            .delete()
            .await?;
        AuditRecord::write(
            Some(actor.id),
            AuditAction::RecurringBookingStopped,
            self.id.into(),
            Some(source),
        )
        .await
    }

    /// Decrypts the booking form, dated on the next date.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when the form does not decrypt for this template.
    pub async fn draft(&self) -> laravel::Result<Draft> {
        let plaintext = encryption::decrypt(
            self.vereniging_id,
            &encryption::record("recurring_bookings", self.id, "form"),
            &self.form,
        )
        .await?;
        let mut draft: Draft = serde_json::from_slice(&plaintext).map_err(|_| KeyError::Undecryptable)?;
        draft.date = Some(self.next_on);

        Ok(draft)
    }

    /// Decrypts the counterparty's IBAN.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when the IBAN does not decrypt for this template.
    pub async fn decrypt_iban(&self) -> laravel::Result<Option<String>> {
        let Some(iban) = &self.iban else { return Ok(None) };
        Ok(Some(
            encryption::decrypt_text(
                self.vereniging_id,
                &encryption::record("recurring_bookings", self.id, "iban"),
                iban,
            )
            .await?,
        ))
    }
}
