// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authorizable;
use laravel::db::{self, DatabaseError};
use laravel::errors::Status;
use laravel::model::{create, model, row};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use opencash_money::{Balance, Cents, Overflow, Side, Signed};
use serde::{Deserialize, Serialize};

use crate::encryption;
use crate::models::btw_aangifte::is_aangegeven;
use crate::models::{
    Account, AccountId, Asset, AuditAction, AuditRecord, BoekjaarId, BookingKind, Draft, DraftLine, KostenplaatsId,
    LedgerPolicy, McpGrantId, NewAsset, RelatieId, SubkostenplaatsId, User, UserId, VerenigingId, relatie,
};

super::id! {
    /// Identifies a journal entry.
    JournalEntryId
}

/// Why an entry cannot be posted.
#[derive(Debug, thiserror::Error, Status)]
pub enum PostingError {
    #[error("an entry needs a description")]
    #[status(422)]
    NoDescription,
    #[error("an entry needs lines, each with an amount")]
    #[status(422)]
    NoAmount,
    #[error("the debits and credits differ by {0} cents")]
    #[status(422)]
    Unbalanced(i64),
    #[error("the amounts are too large to add up")]
    #[status(422)]
    Overflow(#[from] Overflow),
    #[error("no open boekjaar of the vereniging holds {0}")]
    #[status(422)]
    NoOpenBoekjaar(Date),
    #[error("the entry is a reversal, or a reversal or correction answers it already")]
    #[status(422)]
    AlreadyAnswered,
    #[error("the boekjaar holds its opening entry already")]
    #[status(422)]
    OpeningExists,
    #[error("the btw tijdvak that holds {0} is aangegeven, so no line takes a btw-code there")]
    #[status(422)]
    AangegevenTijdvak(Date),
    #[error("{0} lies before the switch to OpenCash; the XAF of the package before holds that part")]
    #[status(422)]
    BeforeSwitch(Date),
    #[error("only a line on an account with open items per relatie names a relatie")]
    #[status(422)]
    RelatieElsewhere,
}

/// A line of an entry still to be posted.
#[derive(Clone, Debug)]
pub struct NewLine {
    pub account: AccountId,
    pub booking: Signed,
    /// Required on a result account; the database fills in Algemeen when it is missing there.
    pub kostenplaats: Option<KostenplaatsId>,
    /// Optional, and only one under `kostenplaats`, which the database checks.
    pub subkostenplaats: Option<SubkostenplaatsId>,
    pub btw_code: Option<String>,
    /// The RGS mutatie code: a level-5 code under the code of a balans account, which the database
    /// checks.
    pub rgs_mutatie: Option<String>,
    /// Who owes or is owed the amount, on an account with open items per relatie only.
    pub relatie: Option<RelatieId>,
}

/// An entry that balances, ready to post. Only [`NewEntry::new`] makes one.
#[derive(Debug)]
pub struct NewEntry {
    booked_on: Date,
    description: String,
    lines: Vec<NewLine>,
    line_count: i32,
    /// Why the entry was booked as it is, where OpenCash warned.
    reason: Option<String>,
    /// The beginbalans of the first boekjaar.
    opening: bool,
    /// The rule that posts the entry without a click.
    automatic: Option<Automatic>,
    /// The fixed assets made with the entry, each of the line at its index.
    assets: Vec<(usize, NewAsset)>,
}

/// The rule that posted an entry without a click, under the setting the penningmeester turned on;
/// the entry's poster is who turned it on.
// NOTE: AWR art. 52 lid 6: the administratie gives the inspecteur insight into how it works, so an
// automatic entry records "OpenCash automatisch", the rule and who enabled it (docs/ARCHITECTURE.md 4.12).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Automatic {
    /// A day's proposal of Mollie payments, refunds and chargebacks.
    MollieDay,
    /// The costs Mollie withheld from a settlement.
    MollieSettlement,
    /// The btw on Mollie's invoice.
    MollieInvoice,
}

impl NewEntry {
    /// Checks that the lines balance.
    ///
    /// # Errors
    ///
    /// Returns a [`PostingError`] for a blank description, no lines or a line of zero, and for
    /// debits and credits that differ.
    pub fn new(booked_on: Date, description: String, lines: Vec<NewLine>) -> Result<Self, PostingError> {
        if description.trim().is_empty() {
            return Err(PostingError::NoDescription);
        }
        if lines.is_empty() || lines.iter().any(|line| line.booking.amount.get() == 0) {
            return Err(PostingError::NoAmount);
        }
        let balance = lines
            .iter()
            .try_fold(Balance::ZERO, |balance, line| balance.checked_post(line.booking))?;
        if !balance.is_zero() {
            return Err(PostingError::Unbalanced(balance.cents().get()));
        }
        let line_count = i32::try_from(lines.len()).map_err(|_| Overflow)?;

        Ok(Self {
            booked_on,
            description,
            lines,
            line_count,
            reason: None,
            opening: false,
            automatic: None,
            assets: Vec::new(),
        })
    }

    /// Joins entries into one with the date and description of the first, and adds their lines
    /// on `net` up into one line.
    ///
    /// # Errors
    ///
    /// Returns a [`PostingError`] for no entries, an overflow, or the errors of [`NewEntry::new`].
    pub fn joined(entries: Vec<Self>, net: AccountId) -> Result<Self, PostingError> {
        let mut entries = entries.into_iter();
        let Some(first) = entries.next() else {
            return Err(PostingError::NoAmount);
        };
        let mut lines = Vec::new();
        let mut balance = Balance::ZERO;
        for line in std::iter::once(first.lines)
            .chain(entries.map(|entry| entry.lines))
            .flatten()
        {
            if line.account == net && line.kostenplaats.is_none() && line.btw_code.is_none() {
                balance = balance.checked_post(line.booking)?;
            } else {
                lines.push(line);
            }
        }
        if let Some(side) = balance.side() {
            lines.push(NewLine {
                account: net,
                booking: Signed::new(side, balance.amount()),
                kostenplaats: None,
                subkostenplaats: None,
                btw_code: None,
                rgs_mutatie: None,
                relatie: None,
            });
        }

        Self::new(first.booked_on, first.description, lines)
    }

    /// Makes the entry the beginbalans of the first boekjaar: only the penningmeester posts it,
    /// on the first day of that boekjaar, on balans accounts only.
    #[must_use]
    pub fn opening(self) -> Self {
        Self { opening: true, ..self }
    }

    /// Marks the entry as posted by `rule` without a click.
    #[must_use]
    pub fn automatic(self, rule: Option<Automatic>) -> Self {
        Self {
            automatic: rule,
            ..self
        }
    }

    /// The accounts of the lines that name no relatie.
    pub fn unnamed_accounts(&self) -> impl Iterator<Item = AccountId> {
        self.lines
            .iter()
            .filter(|line| line.relatie.is_none())
            .map(|line| line.account)
    }

    /// Names `relatie` on the lines of `account` that name none, for a source that knows whose
    /// open item it books; posting refuses it when `account` holds no open items.
    #[must_use]
    pub fn naming(mut self, account: AccountId, relatie: RelatieId) -> Self {
        for line in self.lines.iter_mut().filter(|line| line.account == account) {
            line.relatie.get_or_insert(relatie);
        }
        self
    }

    /// Makes each asset of the line at its index when the entry posts, in the same transaction.
    #[must_use]
    pub fn making(self, assets: Vec<(usize, NewAsset)>) -> Self {
        Self { assets, ..self }
    }

    /// Keeps the reason the booker gave for overriding a warning, such as a btw amount that
    /// differs from its tariff.
    #[must_use]
    pub fn because(self, reason: String) -> Self {
        Self {
            reason: Some(reason),
            ..self
        }
    }

    /// Adds the reason the booker gave for booking past a reminder, such as a begroting the entry
    /// goes over, to the reason it keeps; none keeps the entry as it is.
    #[must_use]
    pub fn overriding(self, reason: Option<String>) -> Self {
        let Some(reason) = reason.filter(|reason| !reason.trim().is_empty()) else {
            return self;
        };
        let reason = match self.reason {
            Some(kept) => format!("{kept}\n{reason}"),
            None => reason,
        };
        Self {
            reason: Some(reason),
            ..self
        }
    }
}

/// A posted journal entry. The database numbers it in its boekjaar and refuses to change it.
#[model(table = "journal_entries")]
pub struct JournalEntry {
    pub id: JournalEntryId,
    #[default]
    pub vereniging_id: VerenigingId,
    /// The boekjaar that holds `booked_on`.
    #[default]
    pub boekjaar_id: BoekjaarId,
    /// The number in its boekjaar, without gaps.
    #[default]
    pub number: i64,
    pub booked_on: Date,
    /// Encrypted under the vereniging's key, as record `journal_entries/<id>/description`.
    pub description: Vec<u8>,
    pub posted_by: UserId,
    #[default]
    pub posted_at: Timestamp,
    /// The entry this one reverses.
    pub reverses: Option<JournalEntryId>,
    /// The entry whose reversal this one follows with the corrected lines.
    pub corrects: Option<JournalEntryId>,
    /// Why the original was corrected, on the reversal and the corrected entry, or why a warning
    /// was overridden; encrypted as record `journal_entries/<id>/reason`.
    pub reason: Option<Vec<u8>>,
    pub line_count: i32,
    /// The beginbalans of the vereniging's first boekjaar; a boekjaar holds at most one.
    #[default]
    pub opening: bool,
    /// The rule that posted the entry without a click; `posted_by` turned it on.
    #[default]
    pub automatic: Option<Automatic>,
    /// The MCP grant of the client that posted it, which the entry names.
    pub mcp_grant_id: Option<McpGrantId>,
}

/// What a new entry answers to.
enum Link<'a> {
    None,
    Reverses(JournalEntryId, Option<&'a str>),
    Corrects(JournalEntryId, &'a str),
}

/// A line of a posted journal entry.
#[model(table = "journal_lines")]
pub struct JournalLine {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub journal_entry_id: JournalEntryId,
    pub account_id: AccountId,
    pub kostenplaats_id: Option<KostenplaatsId>,
    pub subkostenplaats_id: Option<SubkostenplaatsId>,
    /// Cents, debit positive and credit negative.
    pub amount: Cents,
    pub btw_code: Option<String>,
    /// The RGS version of `rgs_mutatie`: the account's when the line was posted.
    pub rgs_version: Option<String>,
    pub rgs_mutatie: Option<String>,
    /// Who owes or is owed the amount, on an account with open items per relatie only.
    pub relatie_id: Option<RelatieId>,
}

impl JournalEntry {
    /// Posts an entry in the open boekjaar that holds its date. `source` names the request, job
    /// or command, for the audit record.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, or for an opening entry is not the
    /// penningmeester, [`PostingError::NoOpenBoekjaar`], [`PostingError::OpeningExists`], a
    /// [`KeyError`](crate::encryption::KeyError), and the database's refusal of an account or
    /// kostenplaats of another vereniging.
    pub async fn post(actor: &User, source: &str, entry: NewEntry) -> laravel::Result<Self> {
        if entry.opening {
            actor.authorize(LedgerPolicy::configure, ()).await?;
        }
        actor.authorize(LedgerPolicy::book, ()).await?;

        if entry.assets.is_empty() {
            return Self::book(actor, source, entry, Link::None).await;
        }
        // The entry and its assets are kept together or not at all; boxed, so the rarer path does
        // not grow every caller's future.
        Box::pin(db::transaction(async |_| {
            Self::book(actor, source, entry, Link::None).await
        }))
        .await
    }

    /// Posts the entry that reverses `original`: the same lines on the other side, on
    /// `booked_on`.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, a `404` when the vereniging has no such entry,
    /// and the errors of [`JournalEntry::post`].
    pub async fn reverse(
        actor: &User,
        source: &str,
        original: JournalEntryId,
        booked_on: Date,
        description: String,
    ) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        let lines = reversal_lines(actor.vereniging_id, original).await?;

        Self::book(
            actor,
            source,
            NewEntry::new(booked_on, description, lines)?,
            Link::Reverses(original, None),
        )
        .await
    }

    /// Corrects `original` in one go: the reversal of its lines and the corrected entry, both on
    /// the corrected entry's date and with the same reason. The original never changes.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, a `404` when the vereniging has no such entry,
    /// [`PostingError::AlreadyAnswered`] for a reversal or an entry that was reversed or
    /// corrected before, and the errors of [`JournalEntry::post`].
    // NOTE: BW 2:10 lid 1 and AWR art. 52 lid 1: the administratie keeps what was posted, so a
    // correction adds the reversal and the corrected entry beside the original.
    pub async fn correct(
        actor: &User,
        source: &str,
        original: JournalEntryId,
        corrected: NewEntry,
        reason: &str,
    ) -> laravel::Result<(Self, Self)> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        let vereniging = actor.vereniging_id;
        let entry = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(original))
            .lock_for_update()
            .first_or_fail()
            .await?;
        let answered = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & (Self::reverses.eq(original) | Self::corrects.eq(original)))
            .exists()
            .await?;
        if entry.reverses.is_some() || answered {
            return Err(PostingError::AlreadyAnswered.into());
        }
        let lines = reversal_lines(vereniging, original).await?;
        let reversal = NewEntry::new(corrected.booked_on, entry.decrypt_description().await?, lines)?;
        let reversal = Self::book(actor, source, reversal, Link::Reverses(original, Some(reason))).await?;
        let corrected = Self::book(actor, source, corrected, Link::Corrects(original, reason)).await?;

        Ok((reversal, corrected))
    }

    /// Finds the entry that corrects this one, if any.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn corrected_by(&self) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::vereniging_id.eq(self.vereniging_id) & Self::corrects.eq(self.id))
            .first()
            .await
    }

    /// Finds the entry that reverses this one, if any.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn reversed_by(&self) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::vereniging_id.eq(self.vereniging_id) & Self::reverses.eq(self.id))
            .first()
            .await
    }

    /// Decrypts the reason of a correction.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](crate::encryption::KeyError) when the reason does not decrypt for
    /// this entry.
    pub async fn decrypt_reason(&self) -> laravel::Result<Option<String>> {
        let Some(reason) = &self.reason else {
            return Ok(None);
        };
        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("journal_entries", self.id, "reason"),
            reason,
        )
        .await
        .map(Some)
    }

    /// Decrypts the description.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](crate::encryption::KeyError) when the description does not decrypt
    /// for this entry.
    pub async fn decrypt_description(&self) -> laravel::Result<String> {
        let record = encryption::record("journal_entries", self.id, "description");
        encryption::decrypt_text(self.vereniging_id, &record, &self.description).await
    }

    /// Reads the entry back into a memoriaal form dated `date`, its lines as posted, for a
    /// correction or a copy.
    ///
    /// # Errors
    ///
    /// Returns the database's error, and a key error when the description does not decrypt.
    pub async fn draft(&self, date: Date) -> laravel::Result<Draft> {
        let lines = JournalLine::query()
            .filter(JournalLine::vereniging_id.eq(self.vereniging_id) & JournalLine::journal_entry_id.eq(self.id))
            .order_by(JournalLine::id)
            .get()
            .await?
            .into_iter()
            .map(|line| {
                let cents = line.amount;
                Ok(DraftLine {
                    account: Some(line.account_id),
                    kostenplaats: line.kostenplaats_id,
                    subkostenplaats: line.subkostenplaats_id,
                    cents: None,
                    debit: (cents.get() > 0).then_some(cents.get()),
                    credit: (cents.get() < 0).then(|| cents.magnitude().get()),
                    btw: None,
                    btw_cents: None,
                    rubriek: line.btw_code,
                    rgs_mutatie: line.rgs_mutatie,
                    relatie: line.relatie_id,
                })
            })
            .collect::<laravel::Result<Vec<_>>>()?;

        Ok(Draft {
            kind: BookingKind::Memoriaal,
            date: Some(date),
            description: Some(self.decrypt_description().await?),
            from: None,
            to: None,
            cents: None,
            lines,
            reason: None,
        })
    }

    async fn book(actor: &User, source: &str, entry: NewEntry, link: Link<'_>) -> laravel::Result<Self> {
        let vereniging = actor.vereniging_id;
        check_relaties(vereniging, &entry.lines).await?;
        // The id comes first, because it is bound into the ciphertext.
        let id = db::query!("SELECT nextval('journal_entries_id_seq')")
            .scalar::<JournalEntryId>()
            .await?
            .or_abort(500)?;
        let record = encryption::record("journal_entries", id, "description");
        let booked_on = entry.booked_on;
        let (reverses, corrects, reason, action) = match link {
            Link::None => (None, None, entry.reason.as_deref(), AuditAction::JournalEntryPosted),
            Link::Reverses(original, reason) => (Some(original), None, reason, AuditAction::JournalEntryReversed),
            Link::Corrects(original, reason) => {
                (None, Some(original), Some(reason), AuditAction::JournalEntryCorrected)
            }
        };
        let reason = match reason {
            Some(reason) => Some(
                encryption::encrypt(
                    vereniging,
                    &encryption::record("journal_entries", id, "reason"),
                    reason.as_bytes(),
                )
                .await?,
            ),
            None => None,
        };
        let posted = create!(JournalEntry {
            id,
            vereniging_id: vereniging,
            booked_on,
            description: encryption::encrypt(vereniging, &record, entry.description.as_bytes()).await?,
            posted_by: actor.id,
            reverses,
            corrects,
            reason,
            line_count: entry.line_count,
            opening: entry.opening,
            automatic: entry.automatic,
            mcp_grant_id: laravel::context::get_hidden::<McpGrantId>(crate::mcp::GRANT),
        })
        .await
        .map_err(|error| {
            let constraint = error
                .downcast_ref::<DatabaseError>()
                .and_then(DatabaseError::as_server_error)
                .and_then(|server| server.constraint.as_deref());
            match constraint {
                Some("open_boekjaar") => PostingError::NoOpenBoekjaar(booked_on).into(),
                Some("journal_entries_opening") => PostingError::OpeningExists.into(),
                Some("journal_entries_xaf_switch") => PostingError::BeforeSwitch(booked_on).into(),
                _ => error,
            }
        })?;
        let lines = entry
            .lines
            .into_iter()
            .map(|line| {
                row!(JournalLine {
                    vereniging_id: vereniging,
                    journal_entry_id: id,
                    account_id: line.account,
                    kostenplaats_id: line.kostenplaats,
                    subkostenplaats_id: line.subkostenplaats,
                    amount: line.booking.cents(),
                    btw_code: line.btw_code,
                    rgs_version: None,
                    rgs_mutatie: line.rgs_mutatie,
                    relatie_id: line.relatie,
                })
            })
            .collect::<Vec<_>>();
        JournalLine::insert(lines).await.map_err(|error| {
            if is_aangegeven(&error) {
                PostingError::AangegevenTijdvak(booked_on).into()
            } else {
                error
            }
        })?;
        if !entry.assets.is_empty() {
            let ids: Vec<i64> = JournalLine::query()
                .filter(JournalLine::vereniging_id.eq(vereniging) & JournalLine::journal_entry_id.eq(id))
                .order_by(JournalLine::id)
                .get()
                .await?
                .into_iter()
                .map(|line| line.id)
                .collect();
            for (index, asset) in entry.assets {
                Box::pin(Asset::make(actor, *ids.get(index).or_abort(500)?, asset)).await?;
            }
        }
        AuditRecord::write(Some(actor.id), action, id.into(), Some(source)).await?;

        Ok(posted)
    }
}

/// The lines of `original` on the other side, for its reversal.
/// Refuses a relatie on a line whose account holds no open items per relatie. The foreign key keeps
/// the relatie in the vereniging.
async fn check_relaties(vereniging: VerenigingId, lines: &[NewLine]) -> laravel::Result<()> {
    let named: Vec<AccountId> = lines
        .iter()
        .filter(|line| line.relatie.is_some())
        .map(|line| line.account)
        .collect();
    if named.is_empty() {
        return Ok(());
    }
    let accounts = Account::query()
        .filter(Account::vereniging_id.eq(vereniging) & Account::id.is_in(named))
        .get()
        .await?;
    if accounts
        .iter()
        .all(|account| relatie::holds_open_items(&account.rgs_code))
    {
        Ok(())
    } else {
        Err(PostingError::RelatieElsewhere.into())
    }
}

async fn reversal_lines(vereniging: VerenigingId, original: JournalEntryId) -> laravel::Result<Vec<NewLine>> {
    let lines = JournalLine::query()
        .filter(JournalLine::vereniging_id.eq(vereniging))
        .filter(JournalLine::journal_entry_id.eq(original))
        .order_by(JournalLine::id)
        .get()
        .await?;
    (!lines.is_empty()).then_some(()).or_abort(404)?;

    lines
        .into_iter()
        .map(|line| {
            let cents = line.amount;
            let side = if cents.get() > 0 { Side::Credit } else { Side::Debit };

            Ok(NewLine {
                account: line.account_id,
                booking: Signed::new(side, cents.magnitude()),
                kostenplaats: line.kostenplaats_id,
                subkostenplaats: line.subkostenplaats_id,
                btw_code: line.btw_code,
                rgs_mutatie: line.rgs_mutatie,
                relatie: line.relatie_id,
            })
        })
        .collect::<Result<Vec<_>, Overflow>>()
        .map_err(|error| PostingError::from(error).into())
}
