// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Congressus sale invoices OpenCash keeps for the booking proposal of #58, and the job that
//! reads them (docs/ARCHITECTURE.md 4.4, "Congressus-API").

use laravel::db;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::queue::{Attempt, Queueable, job};
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::congressus::invoices::{Details, InvoiceStatus, Refused, SaleInvoice};
use crate::congressus::{Congressus, CongressusError};
use crate::encryption;
use crate::models::{
    Boekjaar, BoekjaarState, CongressusKey, JournalEntryId, REDACTED, Vereniging, VerenigingId, today,
};

super::id! {
    /// Identifies a Congressus sale invoice OpenCash keeps.
    CongressusInvoiceId
}

/// A Congressus sale invoice, kept once per vereniging on its Congressus id.
#[model(table = "congressus_invoices")]
pub struct CongressusInvoice {
    pub id: CongressusInvoiceId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub congressus_id: i64,
    pub invoice_date: Option<Date>,
    pub status: InvoiceStatus,
    /// The amounts in ten-thousandths of a euro, as Congressus states them.
    pub price_inclusive_vat: i64,
    pub price_exclusive_vat: i64,
    pub vat: i64,
    pub price_paid: i64,
    pub price_unpaid: i64,
    /// Number, type, member, addressee, lines and payments, encrypted as record
    /// `congressus_invoices/<id>/details`.
    pub details: Vec<u8>,
    #[default]
    pub synced_at: Timestamp,
    /// The entry the penningmeester confirmed the invoice with.
    #[default]
    pub journal_entry_id: Option<JournalEntryId>,
    /// The entry that wrote off what stayed unpaid of an uncollectible invoice.
    #[default]
    pub write_off_entry_id: Option<JournalEntryId>,
    /// When the penningmeester skipped the invoice, booked outside OpenCash's proposal.
    #[default]
    pub skipped_at: Option<Timestamp>,
    /// When a redaction took the addressee and the line descriptions out of the details.
    #[default]
    pub redacted_at: Option<Timestamp>,
}

/// How the last sync of a vereniging ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SyncOutcome {
    /// Every page was read; invoices Congressus sent in another form are listed as refused.
    Synced,
    /// The key is past its "Valid until" date.
    Expired,
    /// Congressus refused the key.
    Refused,
    /// The key works, but the administration has no financial module.
    NoFinancialModule,
    /// Congressus did not answer, or not in a form OpenCash reads.
    Unreachable,
}

/// An invoice the last sync refused, by its Congressus id and the field; nothing personal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefusedInvoice {
    pub id: Option<i64>,
    pub field: String,
}

impl From<Refused> for RefusedInvoice {
    fn from(refused: Refused) -> Self {
        Self {
            id: refused.id,
            field: refused.field,
        }
    }
}

impl CongressusInvoice {
    /// Keeps `invoice` for the vereniging in scope: a new row, or the row of its Congressus id
    /// brought up to date.
    async fn keep(vereniging: VerenigingId, invoice: SaleInvoice) -> laravel::Result<()> {
        let details = serde_json::to_vec(&invoice.details)?;
        let existing = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::congressus_id.eq(invoice.id))
            .lock_for_update()
            .first()
            .await?;
        match existing {
            // A redaction keeps what Congressus still holds out of the details.
            Some(mut row) if row.redacted_at.is_some() => update!(row {
                invoice_date: invoice.invoice_date,
                status: invoice.status,
                price_inclusive_vat: invoice.price_inclusive_vat.ten_thousandths(),
                price_exclusive_vat: invoice.price_exclusive_vat.ten_thousandths(),
                vat: invoice.vat.ten_thousandths(),
                price_paid: invoice.price_paid.ten_thousandths(),
                price_unpaid: invoice.price_unpaid.ten_thousandths(),
                synced_at: laravel::now().timestamp(),
            })
            .await
            .map(drop),
            Some(mut row) => {
                let id = row.id;
                update!(row {
                    invoice_date: invoice.invoice_date,
                    status: invoice.status,
                    price_inclusive_vat: invoice.price_inclusive_vat.ten_thousandths(),
                    price_exclusive_vat: invoice.price_exclusive_vat.ten_thousandths(),
                    vat: invoice.vat.ten_thousandths(),
                    price_paid: invoice.price_paid.ten_thousandths(),
                    price_unpaid: invoice.price_unpaid.ten_thousandths(),
                    details: encryption::encrypt(
                        vereniging,
                        &encryption::record("congressus_invoices", id, "details"),
                        &details
                    )
                    .await?,
                    synced_at: laravel::now().timestamp(),
                })
                .await
                .map(drop)
            }
            None => {
                // The id comes first, because it is bound into the ciphertext.
                let id = db::query!("SELECT nextval('congressus_invoices_id_seq')")
                    .scalar::<i64>()
                    .await?
                    .or_abort(500)?;
                let id = CongressusInvoiceId::from(id);
                create!(CongressusInvoice {
                    id,
                    vereniging_id: vereniging,
                    congressus_id: invoice.id,
                    invoice_date: invoice.invoice_date,
                    status: invoice.status,
                    price_inclusive_vat: invoice.price_inclusive_vat.ten_thousandths(),
                    price_exclusive_vat: invoice.price_exclusive_vat.ten_thousandths(),
                    vat: invoice.vat.ten_thousandths(),
                    price_paid: invoice.price_paid.ten_thousandths(),
                    price_unpaid: invoice.price_unpaid.ten_thousandths(),
                    details: encryption::encrypt(
                        vereniging,
                        &encryption::record("congressus_invoices", id, "details"),
                        &details
                    )
                    .await?,
                })
                .await
                .map(drop)
            }
        }
    }
}

impl CongressusInvoice {
    /// Decrypts the number, type, member, addressee, lines and payments.
    ///
    /// # Errors
    ///
    /// Returns a key error when the details do not decrypt, and a JSON error when they do not read.
    pub async fn decrypt_details(&self) -> laravel::Result<Details> {
        let plain = encryption::decrypt(
            self.vereniging_id,
            &encryption::record("congressus_invoices", self.id, "details"),
            &self.details,
        )
        .await?;

        Ok(serde_json::from_slice(&plain)?)
    }
}

impl CongressusInvoice {
    /// Takes the addressee and the line descriptions out of the invoices booked or written off by
    /// `entry`, for a redaction of its description. The member id stays, because a write-off picks
    /// the receivable account by it.
    ///
    /// # Errors
    ///
    /// Returns a key error, a JSON error and the database's error.
    pub(crate) async fn redact(vereniging: VerenigingId, entry: JournalEntryId) -> laravel::Result<()> {
        let invoices = Self::query()
            .filter(
                Self::vereniging_id.eq(vereniging)
                    & (Self::journal_entry_id.eq(entry) | Self::write_off_entry_id.eq(entry))
                    & Self::redacted_at.is_null(),
            )
            .lock_for_update()
            .get()
            .await?;
        for mut invoice in invoices {
            let mut details = invoice.decrypt_details().await?;
            details.addressee = details.addressee.map(|_| REDACTED.to_owned());
            for item in &mut details.items {
                item.description = item.description.as_ref().map(|_| REDACTED.to_owned());
            }
            let details = encryption::encrypt(
                vereniging,
                &encryption::record("congressus_invoices", invoice.id, "details"),
                &serde_json::to_vec(&details)?,
            )
            .await?;
            update!(invoice {
                details,
                redacted_at: Some(laravel::now().timestamp()),
            })
            .await?;
        }

        Ok(())
    }
}

/// The job that reads a vereniging's sale invoices from Congressus. It waits on the queue with
/// the vereniging's id only.
#[derive(Debug, Queueable)]
pub struct CongressusSync {
    pub vereniging: VerenigingId,
}

impl CongressusSync {
    /// Queues a sync for every approved vereniging with a Congressus key that has not reached its
    /// read-only days.
    ///
    /// # Errors
    ///
    /// Returns the database's or the queue's error.
    pub async fn dispatch_all() -> laravel::Result<()> {
        let today = today()?;
        let due = db::query!("SELECT verenigingen_with_congressus_key({today})")
            .select_as::<VerenigingId>()
            .await?;
        for vereniging in due {
            Self { vereniging }.dispatch().await?;
        }

        Ok(())
    }
}

// NOTE: Congressus API v30, "Rate limiting": a 429 releases the job until `Retry-After`; an
// outage retries within the hour, and each page is its own transaction, so a retry books once.
#[job(
    name = "congressus.sync",
    unique_for = 1.hours(),
    retry_for = 1.hours(),
    max_errors = 3,
    backoff = [1.minutes(), 5.minutes()],
    timeout = 10.minutes(),
)]
impl CongressusSync {
    fn unique_id(&self) -> VerenigingId {
        self.vereniging
    }

    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        if let Ran::RetryAfter(seconds) = Self::run(self.vereniging).await? {
            attempt.release(i64::try_from(seconds)?.seconds());
        }

        Ok(())
    }
}

/// What a sync run asks of its job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ran {
    /// The run ended and recorded how.
    Done,
    /// Congressus is rate-limiting the administration; run again after this many seconds.
    RetryAfter(u64),
}

impl CongressusSync {
    /// Reads the sale invoices of `vereniging` from Congressus and records how the run ended.
    ///
    /// # Errors
    ///
    /// Returns [`CongressusError::Unreachable`], `Failed` or `Unreadable` after recording the
    /// outage, so the job retries; and the database's or the key service's error.
    pub async fn run(vereniging: VerenigingId) -> laravel::Result<Ran> {
        let Some((api, period)) = vereniging
            .scope(async || {
                let Some(key) = CongressusKey::of(vereniging).await? else {
                    return Ok(None);
                };
                // NOTE: docs/ARCHITECTURE.md 4.11 ("Inactief"): a dormant vereniging has its
                // koppelingen off, so OpenCash reads nothing from Congressus for it.
                if Vereniging::find_or_fail(vereniging).await?.is_dormant()? {
                    return Ok(None);
                }
                Ok(Some((key.api().await?, open_period(vereniging).await?)))
            })
            .await?
        else {
            return Ok(Ran::Done);
        };

        let outcome = match period {
            Some((from, to)) => read(&api, vereniging, from, to).await?,
            None => Ok(Vec::new()),
        };
        let (result, refused) = match outcome {
            Ok(refused) => (SyncOutcome::Synced, refused),
            Err(CongressusError::RateLimited(seconds)) => return Ok(Ran::RetryAfter(seconds)),
            Err(CongressusError::Expired) => (SyncOutcome::Expired, Vec::new()),
            // NOTE: decided on #58 (2026-12-18): a 403 on `/sale-invoices` with a key that passed
            // its check means the administration has no financial module.
            Err(CongressusError::Refused(403)) => (SyncOutcome::NoFinancialModule, Vec::new()),
            Err(CongressusError::Refused(_)) => (SyncOutcome::Refused, Vec::new()),
            Err(
                error @ (CongressusError::Unreachable(_) | CongressusError::Failed(_) | CongressusError::Unreadable),
            ) => {
                vereniging
                    .scope(async || CongressusKey::record_sync(vereniging, SyncOutcome::Unreachable, None).await)
                    .await?;
                return Err(error.into());
            }
        };
        vereniging
            .scope(async || CongressusKey::record_sync(vereniging, result, Some(refused)).await)
            .await?;

        Ok(Ran::Done)
    }
}

/// Returns the first and last day of the vereniging's open boekjaren, if it has any.
async fn open_period(vereniging: VerenigingId) -> laravel::Result<Option<(Date, Date)>> {
    let open = Boekjaar::query()
        .filter(Boekjaar::vereniging_id.eq(vereniging) & Boekjaar::state.eq(BoekjaarState::Open))
        .get()
        .await?;
    let from = open.iter().map(|boekjaar| boekjaar.starts_on).min();
    let to = open.iter().map(|boekjaar| boekjaar.ends_on).max();

    Ok(from.zip(to))
}

/// Reads every page from `from` to `to`, keeping each page in its own transaction, and returns the
/// invoices it refused, or why Congressus gave no page.
///
/// # Errors
///
/// Returns the database's error or the key service's error.
async fn read(
    api: &Congressus,
    vereniging: VerenigingId,
    from: Date,
    to: Date,
) -> laravel::Result<Result<Vec<RefusedInvoice>, CongressusError>> {
    let mut refused = Vec::new();
    let mut page = 1;
    loop {
        let answer = match api.sale_invoices(from, to, page).await {
            Ok(answer) => answer,
            Err(error) => return Ok(Err(error)),
        };
        let mut invoices = Vec::with_capacity(answer.data.len());
        for raw in &answer.data {
            match SaleInvoice::read(raw) {
                Ok(Some(invoice)) => invoices.push(invoice),
                Ok(None) => {}
                Err(problem) => refused.push(RefusedInvoice::from(problem)),
            }
        }
        vereniging
            .scope(async || {
                for invoice in invoices {
                    CongressusInvoice::keep(vereniging, invoice).await?;
                }
                Ok(())
            })
            .await?;
        match (answer.has_next, answer.next_num) {
            (true, Some(next)) if next > page => page = next,
            _ => return Ok(Ok(refused)),
        }
    }
}
