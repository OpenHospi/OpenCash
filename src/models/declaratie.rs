// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Declaraties: what a member paid for the vereniging, handed in with the receipt, and the
//! penningmeester's decision on it (docs/ARCHITECTURE.md 4.5).

use std::collections::HashMap;
use std::sync::Arc;

use laravel::auth::{Authorizable, policy};
use laravel::db;
use laravel::errors::Status;
use laravel::http::UploadedFile;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::config::declaraties::DeclaratieLimits;
use crate::encryption;
use crate::mail::DeclaratieNotice;
use crate::models::{
    Account, AccountId, AuditAction, AuditRecord, BankLine, Boekjaar, BoekjaarState, Booking, BookingKind, BookingLine,
    BtwStatus, Categories, Document, DocumentError, DocumentId, JournalEntry, JournalEntryId, JournalLine,
    KostenplaatsId, LedgerPolicy, ReadUpload, Relatie, RelatieId, RoleKind, Subkostenplaats, SubkostenplaatsId, User,
    UserId, Vereniging, VerenigingId, today, typed_iban,
};
use crate::rules::BtwTariefKind;
use opencash_money::Cents;

super::id! {
    /// Identifies a declaratie.
    DeclaratieId
}

/// The RGS code of Te betalen declaraties, which an approval credits and the repayment debits.
// NOTE: RGS 3.9: BSchOvsLed (1209145) Ledenrekeningen, the default chart's 1410.
pub const TE_BETALEN_DECLARATIES: &str = "BSchOvsLed";

/// The largest invoice, in cents, for which a simplified invoice is enough to deduct its btw.
// NOTE: Wet OB 1968 art. 34d lid 1 onder a (in force since 2025-01-01): "niet hoger is dan € 100".
pub const SIMPLIFIED_INVOICE_CENTS: i64 = 10_000;

/// Where a declaratie stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "snake_case")]
pub enum DeclaratieStatus {
    Ingediend,
    Goedgekeurd,
    Afgewezen,
    Uitbetaald,
}

/// What a declaratie paid for; only the volunteer's own costs count toward the
/// vrijwilligersregeling.
// NOTE: Belastingdienst, "Vrijwilligersregeling" (vendored) and Handboek Loonheffingen 2026 §18.20
// voorbeeld 1: a purchase for the vereniging is no vergoeding, reiskosten on top of one are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "snake_case")]
pub enum DeclaratieKind {
    Aankoop,
    EigenKosten,
}

/// The btw on the bon of a declaratie as the penningmeester reads it: a tariff, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "lowercase")]
pub enum DeclaratieBtw {
    Hoog,
    Laag,
    Geen,
}

impl DeclaratieBtw {
    fn tariff(self) -> Option<BtwTariefKind> {
        match self {
            Self::Hoog => Some(BtwTariefKind::Hoog),
            Self::Laag => Some(BtwTariefKind::Laag),
            Self::Geen => None,
        }
    }
}

/// Why a declaratie cannot be decided or paid.
#[derive(Debug, thiserror::Error, Status)]
pub enum DeclaratieError {
    #[error("the declaratie was decided already")]
    #[status(422)]
    Decided,
    #[error("nobody decides on their own declaratie")]
    #[status(403)]
    Own,
}

/// A declaratie of a member. The submitter's fields never change; the penningmeester decides once.
#[model(table = "declaraties")]
pub struct Declaratie {
    pub id: DeclaratieId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub submitted_by: UserId,
    #[default]
    pub submitted_at: Timestamp,
    /// The receipt or invoice.
    pub document_id: Option<DocumentId>,
    /// The date of the expense.
    pub spent_on: Date,
    pub cents: Cents,
    /// Encrypted as record `declaraties/<id>/description`.
    pub description: Vec<u8>,
    /// Encrypted as record `declaraties/<id>/iban`.
    pub iban: Option<Vec<u8>>,
    /// The account holder's name, encrypted as record `declaraties/<id>/holder`.
    pub holder: Option<Vec<u8>>,
    /// The blind index of the IBAN, as a bank line indexes its counterparty's IBAN.
    pub iban_index: Option<Vec<u8>>,
    /// The submitter used the IBAN for no declaratie before, and it is not the submitter's IBAN from
    /// the issuer.
    pub new_iban: bool,
    /// Why the member handed it in past the deadline, encrypted as record
    /// `declaraties/<id>/late_reason`; only a late declaratie has one.
    pub late_reason: Option<Vec<u8>>,
    #[default]
    pub status: DeclaratieStatus,
    pub kind: Option<DeclaratieKind>,
    pub decided_by: Option<UserId>,
    pub decided_at: Option<Timestamp>,
    /// Why it was rejected, encrypted as record `declaraties/<id>/reason`.
    pub reason: Option<Vec<u8>>,
    pub journal_entry_id: Option<JournalEntryId>,
    pub paid_entry_id: Option<JournalEntryId>,
}

/// What a member hands in. The IBAN and holder come from the member's last declaratie when
/// `reuse` is set.
#[laravel::input]
#[derive(rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[validate(authenticated)]
pub struct Submission {
    /// Required; [`Declaratie::hand_in`] refuses a declaratie without one.
    #[validate(
        mimes("pdf", "jpg", "png", "webp", "heif").message("documentKind"),
        max_kilobytes(10240).message("documentSize")
    )]
    #[schemars(skip)]
    pub receipt: Option<UploadedFile>,
    #[validate(required.message("required"), invalid = "date")]
    #[schemars(with = "String", extend("format" = "date"))]
    pub date: Date,
    #[validate(required.message("required"), min_value(1).message("amount"))]
    pub cents: i64,
    #[validate(required.message("required"), max_length(500).message("descriptionLength"))]
    pub description: String,
    #[serde(default)]
    pub reuse: bool,
    #[validate(max_length(42).message("iban"))]
    pub iban: Option<String>,
    #[validate(max_length(200).message("counterpartyLength"))]
    pub holder: Option<String>,
    /// Why the declaratie comes past the deadline; asked only then.
    #[validate(max_length(500).message("descriptionLength"))]
    pub late_reason: Option<String>,
}

/// How the penningmeester books a declaratie on approval.
#[laravel::input]
#[derive(rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[validate(authenticated)]
pub struct Approval {
    #[validate(required.message("required"))]
    pub account: AccountId,
    /// Required; [`Declaratie::approve`] refuses an approval without one.
    pub kostenplaats: Option<KostenplaatsId>,
    /// Required when the kostenplaats has active subkostenplaatsen.
    pub subkostenplaats: Option<SubkostenplaatsId>,
    #[validate(required.message("required"), invalid = "required")]
    pub kind: DeclaratieKind,
    /// The btw on the receipt, required while the vereniging is btw-plichtig on the date of the
    /// expense; `geen` books the whole amount as cost.
    pub btw: Option<DeclaratieBtw>,
    #[validate(min_value(0).message("btwAmount"))]
    pub btw_cents: Option<i64>,
    /// The receipt is the invoice that Wet OB 1968 art. 35a asks to deduct the btw.
    #[serde(default)]
    pub invoice: bool,
    /// Why a typed btw amount differs from its tariff.
    #[validate(max_length(500).message("descriptionLength"))]
    pub reason: Option<String>,
    /// Why the approval is booked past a reminder, such as a begroting it goes over.
    #[validate(max_length(500).message("descriptionLength"))]
    pub overridden: Option<String>,
}

/// Why the penningmeester rejects a declaratie.
#[laravel::input]
#[derive(rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[validate(authenticated)]
pub struct Rejection {
    #[validate(required.message("required"), max_length(500).message("descriptionLength"))]
    pub reason: String,
}

/// The IBAN and holder a member gave last, which the next declaratie may reuse.
pub struct Payee {
    pub iban: String,
    pub holder: String,
}

#[derive(db::FromRow)]
struct Payable {
    id: DeclaratieId,
    iban_index: Vec<u8>,
    cents: Cents,
    account_id: AccountId,
    relatie_id: Option<RelatieId>,
}

/// An approved declaratie that a waiting bank line may pay: its id, the account it was booked to
/// and the member's relatie its approval named there.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Repayment {
    pub declaratie: DeclaratieId,
    pub account: AccountId,
    pub relatie: Option<RelatieId>,
}

impl Declaratie {
    /// Hands in a declaratie of `actor`, with its receipt kept as a document of the vereniging.
    /// Nothing is booked, and the member gets an e-mail.
    ///
    /// # Errors
    ///
    /// Returns a `429` past the member's limit, a validation error on `iban` for an IBAN that
    /// fails its check or is missing, on `holder` when it is missing, on `late_reason` for a late
    /// declaratie without one, on `receipt` for a file OpenCash does not keep, a [`KeyError`](encryption::KeyError), and
    /// the error of the file storage.
    // NOTE: docs/ARCHITECTURE.md 4.4 and 4.5 (owner, 2026-12-15 and 2026-12-16): every member hands
    // in the receipt, date, amount, description, IBAN and holder; ASVS 5.0 2.4.1 limits how often.
    pub async fn submit(actor: &User, mut form: Submission) -> laravel::Result<Self> {
        let file = form.receipt.take();
        Self::hand_in(actor, form, async || match &file {
            Some(file) => Some(Document::read(file).await),
            None => None,
        })
        .await
    }

    /// Hands in a declaratie of `actor` as [`Declaratie::submit`] does, with the receipt that
    /// `receipt` reads once the form's own fields passed; `None` when no receipt came.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Declaratie::submit`].
    pub async fn hand_in(
        actor: &User,
        form: Submission,
        receipt: impl AsyncFnOnce() -> Option<Result<Arc<ReadUpload>, DocumentError>>,
    ) -> laravel::Result<Self> {
        let config = laravel::config();
        let limits = config.section::<DeclaratieLimits>();
        rate_limit::attempt(
            &format!("declaraties|user:{}", actor.id),
            Limit::per_hour(limits.per_user),
        )
        .await??;
        let vereniging = actor.vereniging_id;
        let payee = if form.reuse {
            match Self::last_payee(actor).await? {
                Some(payee) => payee,
                None => invalid!(iban => "required"),
            }
        } else {
            let typed = form.iban.as_deref().unwrap_or_default();
            if typed.trim().is_empty() {
                invalid!(iban => "required");
            }
            let Some(iban) = typed_iban(typed) else {
                invalid!(iban => "iban");
            };
            let holder = form.holder.as_deref().map(str::trim).unwrap_or_default();
            if holder.is_empty() {
                invalid!(holder => "required");
            }
            Payee {
                iban: iban.as_str().to_owned(),
                holder: holder.to_owned(),
            }
        };
        let description = form.description.trim();
        if description.is_empty() {
            invalid!(description => "required");
        }
        let read = match receipt().await {
            None => invalid!(receipt => "required"),
            Some(Ok(read)) => read,
            Some(Err(error)) => match error.message() {
                Some(message) => invalid!(receipt => message),
                None => return Err(error.into()),
            },
        };
        // NOTE: docs/ARCHITECTURE.md 4.5 and the decision on #437: a late declaratie is accepted
        // with the member's reason, never refused.
        let late_reason = if form.date < Self::late_before(vereniging).await? {
            match form.late_reason.as_deref().map(str::trim) {
                Some(reason) if !reason.is_empty() => Some(reason),
                _ => invalid!(late_reason => "lateReason"),
            }
        } else {
            None
        };
        let document = Document::keep(actor.vereniging_id, actor.id, Some(actor.id), None, &read, None).await?;

        let iban_index = BankLine::index_of_counterparty(vereniging, &payee.iban).await?;
        // NOTE: ARCHITECTURE 4.5: the member's own IBAN in Congressus, the vereniging's member
        // administration, is known as well as one the member used before.
        let used = actor.issuer_iban_index.as_ref() == Some(&iban_index)
            || Self::query()
                .filter(
                    Self::vereniging_id.eq(vereniging)
                        & Self::submitted_by.eq(actor.id)
                        & Self::iban_index.eq(iban_index.clone()),
                )
                .exists()
                .await?;
        // The id comes first, because it is bound into every ciphertext.
        let id = db::query!("SELECT nextval('declaraties_id_seq')")
            .scalar::<DeclaratieId>()
            .await?
            .or_abort(500)?;
        let seal = async |column: &str, value: &str| {
            encryption::encrypt(
                vereniging,
                &encryption::record("declaraties", id, column),
                value.as_bytes(),
            )
            .await
        };
        let declaratie = create!(Self {
            id,
            vereniging_id: vereniging,
            submitted_by: actor.id,
            document_id: Some(document.id),
            spent_on: form.date,
            cents: Cents::new(form.cents)?,
            description: seal("description", description).await?,
            iban: Some(seal("iban", &payee.iban).await?),
            holder: Some(seal("holder", &payee.holder).await?),
            iban_index: Some(iban_index),
            new_iban: !used,
            late_reason: match late_reason {
                Some(reason) => Some(seal("late_reason", reason).await?),
                None => None,
            },
        })
        .await?;
        AuditRecord::write(Some(actor.id), AuditAction::DeclaratieSubmitted, id.into(), None).await?;
        DeclaratieNotice {
            vereniging,
            declaratie: id,
        }
        .dispatch()
        .await?;

        Ok(declaratie)
    }

    /// Returns the first expense date that is on time today: the deadline's days before today, and
    /// never inside a boekjaar that is closed.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: decision on #437 (2026-12-18): the deadline counts days after the expense date, and an
    // expense in a closed boekjaar is late by itself.
    pub async fn late_before(vereniging: VerenigingId) -> laravel::Result<Date> {
        let days = Self::deadline_days(vereniging).await?;
        let by_deadline = today()?.checked_sub(i64::from(days).days())?;
        let closed_until = Boekjaar::query()
            .filter(Boekjaar::vereniging_id.eq(vereniging) & Boekjaar::state.ne(BoekjaarState::Open))
            .order_by(Boekjaar::ends_on.desc())
            .first()
            .await?
            .map(|boekjaar| boekjaar.ends_on.tomorrow())
            .transpose()?;

        Ok(closed_until.map_or(by_deadline, |closed| closed.max(by_deadline)))
    }

    /// Returns the days after its expense within which a declaratie of `vereniging` is on time.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn deadline_days(vereniging: VerenigingId) -> laravel::Result<i16> {
        db::query!("SELECT declaratie_deadline_days FROM verenigingen WHERE id = {vereniging}")
            .scalar::<i16>()
            .await?
            .or_abort(404)
    }

    /// Sets the days after its expense within which a declaratie is on time.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and a validation error on `days`
    /// below 1, which the database refuses as well.
    pub async fn set_deadline_days(actor: &User, days: i16) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        if days < 1 {
            invalid!(days => "deadlineDays");
        }
        let id = actor.vereniging_id;
        db::query!("UPDATE verenigingen SET declaratie_deadline_days = {days} WHERE id = {id}")
            .update()
            .await?;

        AuditRecord::write(Some(actor.id), AuditAction::DeclaratieDeadlineSet, id.into(), None).await
    }

    /// Finds a declaratie that `user` may read: an own one, or any for whoever reads them all.
    ///
    /// # Errors
    ///
    /// Returns a `404` for a declaratie of another vereniging, and a `403` for another member's.
    pub async fn of(user: &User, id: DeclaratieId) -> laravel::Result<Self> {
        let declaratie = Self::query()
            .filter(Self::vereniging_id.eq(user.vereniging_id) & Self::id.eq(id))
            .first_or_fail()
            .await?;
        user.authorize(DeclaratiePolicy::view, &declaratie).await?;

        Ok(declaratie)
    }

    /// Lists the own declaraties of `user`, the newest first.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn own(user: &User) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::vereniging_id.eq(user.vereniging_id) & Self::submitted_by.eq(user.id))
            .order_by(Self::id.desc())
            .get()
            .await
    }

    /// Lists the declaraties that wait for a decision, the oldest first.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `user` may not read every declaratie.
    pub async fn waiting(user: &User) -> laravel::Result<Vec<Self>> {
        user.authorize(DeclaratiePolicy::view_any, ()).await?;
        Self::query()
            .filter(Self::vereniging_id.eq(user.vereniging_id) & Self::status.eq(DeclaratieStatus::Ingediend))
            .order_by(Self::id)
            .get()
            .await
    }

    /// Lists every declaratie whose expense falls in `boekjaar`, only those with `status` when
    /// given, the newest expense first.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `user` may not read every declaratie.
    pub async fn of_boekjaar(
        user: &User,
        boekjaar: &Boekjaar,
        status: Option<DeclaratieStatus>,
    ) -> laravel::Result<Vec<Self>> {
        user.authorize(DeclaratiePolicy::view_any, ()).await?;
        let mut query = Self::query().filter(
            Self::vereniging_id.eq(user.vereniging_id)
                & Self::spent_on.ge(boekjaar.starts_on)
                & Self::spent_on.le(boekjaar.ends_on),
        );
        if let Some(status) = status {
            query = query.filter(Self::status.eq(status));
        }
        query
            .order_by(Self::spent_on.desc())
            .order_by(Self::id.desc())
            .get()
            .await
    }

    /// Counts the declaraties of `vereniging` that wait for a decision.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn count_waiting(vereniging: VerenigingId) -> laravel::Result<u64> {
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::status.eq(DeclaratieStatus::Ingediend))
            .count()
            .await
    }

    /// Counts the approved declaraties of `vereniging` that wait for payment.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn count_approved(vereniging: VerenigingId) -> laravel::Result<u64> {
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::status.eq(DeclaratieStatus::Goedgekeurd))
            .count()
            .await
    }

    /// Approves a waiting declaratie and books it on the date of the expense: the cost on its
    /// kostenplaats and the deductible btw, against Te betalen declaraties. The entry gets the
    /// receipt.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, [`DeclaratieError::Own`] for the
    /// actor's own declaratie, [`DeclaratieError::Decided`] for one decided before, a validation
    /// error on `account` without an enabled Te betalen declaraties, and the errors of the booking
    /// form and of [`JournalEntry::post`].
    // NOTE: docs/ARCHITECTURE.md 4.5 "Boeken van een declaratie"; BW 2:362 lid 5: the cost belongs
    // to the boekjaar of the expense. Wet OB 1968 art. 15 lid 1 onder a and art. 35a: btw is
    // deducted only on an invoice, so without one it stays in the cost.
    pub async fn approve(actor: &User, source: &str, id: DeclaratieId, form: Approval) -> laravel::Result<Self> {
        let mut declaratie = Self::decidable(actor, id).await?;
        let vereniging = actor.vereniging_id;
        let mut payable: Vec<_> = Account::bookable(vereniging, declaratie.spent_on)
            .await?
            .into_iter()
            .filter(|account| account.rgs_code == TE_BETALEN_DECLARATIES)
            .collect();
        payable.sort_by(|a, b| a.number.cmp(&b.number));
        let Some(payable) = payable.first() else {
            invalid!(account => "declaratieAccount");
        };
        // NOTE: owner, 2026-12-20 (#1287): a declaratie is booked only on what the penningmeester
        // chose, never on a fallback such as the standard kostenplaats or no btw.
        let Some(kostenplaats) = form.kostenplaats else {
            invalid!(kostenplaats => "required");
        };
        if form.subkostenplaats.is_none()
            && Vereniging::subkostenplaatsen(vereniging).await?
            && Subkostenplaats::query()
                .filter(
                    Subkostenplaats::vereniging_id.eq(vereniging)
                        & Subkostenplaats::kostenplaats_id.eq(kostenplaats)
                        & Subkostenplaats::active.eq(true),
                )
                .count()
                .await?
                > 0
        {
            invalid!(subkostenplaats => "required");
        }
        if form.btw.is_none() && BtwStatus::plichtig_on(vereniging, declaratie.spent_on).await? {
            invalid!(btw => "required");
        }
        let btw = form.btw.and_then(DeclaratieBtw::tariff).filter(|_| form.invoice);
        let booking = Booking {
            kind: BookingKind::Uit,
            date: declaratie.spent_on,
            description: format!("Declaratie {id}: {}", declaratie.decrypt_description().await?),
            from: None,
            to: None,
            cents: None,
            lines: vec![BookingLine {
                account: form.account,
                kostenplaats: form.kostenplaats,
                subkostenplaats: form.subkostenplaats,
                cents: Some(declaratie.cents.get()),
                debit: None,
                credit: None,
                btw,
                btw_cents: btw.and(form.btw_cents),
                rubriek: None,
                rgs_mutatie: None,
                relatie: None,
                asset: None,
            }],
            concept: None,
            recurring: None,
            reason: form.reason,
            document: None,
            files: None,
        };
        let member = User::query()
            .filter(User::vereniging_id.eq(vereniging) & User::id.eq(declaratie.submitted_by))
            .first_or_fail()
            .await?;
        let relatie = Relatie::for_user(actor, &member).await?;
        let entry = booking
            .entry_against(vereniging, Categories::OfKind, payable.id)
            .await?
            .naming(payable.id, relatie)
            .overriding(form.overridden);
        let posted = JournalEntry::post(actor, source, entry).await?;
        update!(declaratie {
            status: DeclaratieStatus::Goedgekeurd,
            kind: Some(form.kind),
            decided_by: Some(actor.id),
            decided_at: Some(laravel::now().timestamp()),
            journal_entry_id: Some(posted.id)
        })
        .await?;
        if let Some(document) = declaratie.document_id {
            Document::link(actor, document, posted.id).await?;
        }
        AuditRecord::write(Some(actor.id), AuditAction::DeclaratieApproved, id.into(), Some(source)).await?;

        Ok(declaratie)
    }

    /// Rejects a waiting declaratie with a reason; nothing is booked.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, [`DeclaratieError::Own`] for the
    /// actor's own declaratie, [`DeclaratieError::Decided`] for one decided before, and a
    /// [`KeyError`](encryption::KeyError).
    pub async fn reject(actor: &User, id: DeclaratieId, form: Rejection) -> laravel::Result<()> {
        let mut declaratie = Self::decidable(actor, id).await?;
        let reason = form.reason.trim();
        if reason.is_empty() {
            invalid!(reason => "required");
        }
        let reason = encryption::encrypt(
            actor.vereniging_id,
            &encryption::record("declaraties", id, "reason"),
            reason.as_bytes(),
        )
        .await?;
        update!(declaratie {
            status: DeclaratieStatus::Afgewezen,
            decided_by: Some(actor.id),
            decided_at: Some(laravel::now().timestamp()),
            reason: Some(reason)
        })
        .await?;

        AuditRecord::write(Some(actor.id), AuditAction::DeclaratieRejected, id.into(), None).await
    }

    /// Closes an approved declaratie with the entry of the bank line that repaid it: the line pays
    /// its whole amount, and the entry books Te betalen declaraties against the bank.
    ///
    /// # Errors
    ///
    /// Returns a validation error on `declaratie` for one that is not approved or of another
    /// amount, and on `account` for an account other than the one the approval credited.
    // NOTE: docs/ARCHITECTURE.md 4.5: "De bankregel van de terugbetaling boekt Nog te betalen
    // declaraties aan Bank" and closes the declaratie.
    pub(crate) async fn pay(
        actor: &User,
        id: DeclaratieId,
        line_cents: Cents,
        account: AccountId,
        entry: JournalEntryId,
    ) -> laravel::Result<()> {
        let vereniging = actor.vereniging_id;
        let mut declaratie = match Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(id))
            .lock_for_update()
            .first()
            .await?
        {
            Some(declaratie) if declaratie.status == DeclaratieStatus::Goedgekeurd => declaratie,
            _ => invalid!(declaratie => "declaratiePaid"),
        };
        if line_cents.negated() != declaratie.cents {
            invalid!(declaratie => "declaratieAmount");
        }
        let credited = JournalLine::query()
            .filter(
                JournalLine::vereniging_id.eq(vereniging)
                    & JournalLine::journal_entry_id.eq(declaratie.journal_entry_id.or_abort(500)?)
                    & JournalLine::amount.lt(Cents::ZERO),
            )
            .first_or_fail()
            .await?;
        if credited.account_id != account {
            invalid!(account => "declaratieAccount");
        }
        update!(declaratie {
            status: DeclaratieStatus::Uitbetaald,
            paid_entry_id: Some(entry)
        })
        .await?;

        AuditRecord::write(Some(actor.id), AuditAction::DeclaratiePaid, id.into(), None).await
    }

    /// Finds, for each counterparty IBAN index and amount, the approved declaratie a bank line of
    /// that amount to that IBAN repays, with the account its approval credited.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn repayments(vereniging: VerenigingId) -> laravel::Result<HashMap<Vec<u8>, HashMap<Cents, Repayment>>> {
        let rows = db::query!(
            "SELECT d.id, d.iban_index, d.cents, l.account_id, l.relatie_id
               FROM declaraties d
               JOIN journal_lines l ON l.vereniging_id = d.vereniging_id AND l.journal_entry_id = d.journal_entry_id
                                   AND l.amount < 0
              WHERE d.vereniging_id = {vereniging} AND d.status = 'goedgekeurd' AND d.iban_index IS NOT NULL
              ORDER BY d.id DESC"
        )
        .select_as::<Payable>()
        .await?;

        // The oldest approved declaratie wins when two have the same IBAN and amount.
        let mut found: HashMap<Vec<u8>, HashMap<Cents, Repayment>> = HashMap::new();
        for row in rows {
            found.entry(row.iban_index).or_default().insert(
                row.cents,
                Repayment {
                    declaratie: row.id,
                    account: row.account_id,
                    relatie: row.relatie_id,
                },
            );
        }

        Ok(found)
    }

    /// Removes, in every vereniging without a hold, the receipt, IBAN and holder of each declaratie
    /// rejected 12 months ago or longer, one declaratie per transaction with its audit record; the
    /// decision and its reason stay. The daily schedule runs it.
    ///
    /// # Errors
    ///
    /// Returns the error of the database or the file storage; the next run clears what is left.
    // NOTE: AVG art. 5 lid 1 onder e; owner, 2026-12-15: the receipt and IBAN of a rejected
    // declaratie go 12 months after the rejection, counted in Dutch calendar days.
    pub async fn clear_rejected() -> laravel::Result<()> {
        let first_kept = today()?
            .checked_sub(12.months())?
            .checked_add(1.day())?
            .in_tz("Europe/Amsterdam")?
            .timestamp();
        let due = db::query!("SELECT verenigingen_with_declaraties_due({first_kept})")
            .select_as::<VerenigingId>()
            .await?;
        for vereniging in due {
            Self::clear_rejected_in(vereniging, first_kept).await?;
        }

        Ok(())
    }

    async fn clear_rejected_in(vereniging: VerenigingId, first_kept: Timestamp) -> laravel::Result<()> {
        let due = vereniging
            .scope(async || {
                Self::query()
                    .filter(
                        Self::vereniging_id.eq(vereniging)
                            & Self::status.eq(DeclaratieStatus::Afgewezen)
                            & Self::decided_at.lt(first_kept)
                            & (Self::document_id.is_not_null() | Self::iban.is_not_null()),
                    )
                    .order_by(Self::id)
                    .get()
                    .await
            })
            .await?;
        for mut declaratie in due {
            let cleared = vereniging
                .scope(async || {
                    // NOTE: docs/ARCHITECTURE.md 4.14: nothing goes while a preservation order runs,
                    // checked again for a hold that started during the run.
                    let held = db::query!("SELECT current_vereniging_held()").scalar::<bool>().await?;
                    if held != Some(false) {
                        return Ok(false);
                    }
                    // The files go first, so a failure later leaves a row that the next run clears.
                    let receipt = declaratie.receipt().await?;
                    if let Some(receipt) = &receipt {
                        receipt.delete_files().await?;
                    }
                    update!(declaratie {
                        document_id: None,
                        iban: None,
                        holder: None,
                        iban_index: None
                    })
                    .await?;
                    if let Some(receipt) = receipt {
                        Document::query()
                            .filter(Document::vereniging_id.eq(vereniging) & Document::id.eq(receipt.id))
                            .delete()
                            .await?;
                    }
                    AuditRecord::write(
                        None,
                        AuditAction::DeclaratieCleared,
                        declaratie.id.into(),
                        Some("declaraties-retention"),
                    )
                    .await?;
                    Ok(true)
                })
                .await?;
            if !cleared {
                break;
            }
        }

        Ok(())
    }

    /// Returns the IBAN and holder of the member's last declaratie that still has them.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when they do not decrypt.
    pub async fn last_payee(user: &User) -> laravel::Result<Option<Payee>> {
        let last = Self::query()
            .filter(
                Self::vereniging_id.eq(user.vereniging_id) & Self::submitted_by.eq(user.id) & Self::iban.is_not_null(),
            )
            .order_by(Self::id.desc())
            .first()
            .await?;
        match last {
            Some(last) => last.payee().await,
            None => Ok(None),
        }
    }

    /// Decrypts the IBAN and its holder, while the declaratie has them.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when they do not decrypt for this declaratie.
    pub async fn payee(&self) -> laravel::Result<Option<Payee>> {
        let (Some(iban), Some(holder)) = (&self.iban, &self.holder) else {
            return Ok(None);
        };

        Ok(Some(Payee {
            iban: self.open("iban", iban).await?,
            holder: self.open("holder", holder).await?,
        }))
    }

    /// Decrypts the description.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when it does not decrypt for this declaratie.
    pub async fn decrypt_description(&self) -> laravel::Result<String> {
        self.open("description", &self.description).await
    }

    /// Decrypts the reason of a rejection.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when it does not decrypt for this declaratie.
    pub async fn decrypt_reason(&self) -> laravel::Result<Option<String>> {
        match &self.reason {
            Some(reason) => self.open("reason", reason).await.map(Some),
            None => Ok(None),
        }
    }

    /// Decrypts why the member handed it in late.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when it does not decrypt for this declaratie.
    pub async fn decrypt_late_reason(&self) -> laravel::Result<Option<String>> {
        match &self.late_reason {
            Some(reason) => self.open("late_reason", reason).await.map(Some),
            None => Ok(None),
        }
    }

    /// Loads the receipt, while the declaratie has one.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn receipt(&self) -> laravel::Result<Option<Document>> {
        let Some(document) = self.document_id else {
            return Ok(None);
        };
        Document::query()
            .filter(Document::vereniging_id.eq(self.vereniging_id) & Document::id.eq(document))
            .first()
            .await
    }

    /// Locks a waiting declaratie that `actor` may decide on.
    async fn decidable(actor: &User, id: DeclaratieId) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let declaratie = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::id.eq(id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        if declaratie.submitted_by == actor.id {
            return Err(DeclaratieError::Own.into());
        }
        if declaratie.status != DeclaratieStatus::Ingediend {
            return Err(DeclaratieError::Decided.into());
        }

        Ok(declaratie)
    }

    async fn open(&self, column: &str, sealed: &[u8]) -> laravel::Result<String> {
        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("declaraties", self.id, column),
            sealed,
        )
        .await
    }
}

/// Who reads which declaraties.
pub struct DeclaratiePolicy;

#[policy]
impl DeclaratiePolicy {
    /// Allows the penningmeester, the aspirant-penningmeester and the kascommissie, who see every
    /// declaratie with its IBAN.
    // NOTE: docs/ARCHITECTURE.md 4.5 and BW 2:48 lid 2: only they see the IBAN; a member without
    // a role sees only the own declaraties.
    pub async fn view_any(user: &User) -> laravel::Result<bool> {
        Ok(user.role().await?.is_some_and(|role| {
            matches!(
                role.kind,
                RoleKind::Penningmeester | RoleKind::AspirantPenningmeester | RoleKind::Kascommissie
            )
        }))
    }

    /// Allows the submitter, and whoever reads every declaratie.
    pub async fn view(user: &User, declaratie: &Declaratie) -> laravel::Result<bool> {
        Ok(declaratie.submitted_by == user.id || Self::view_any(user).await?)
    }
}
