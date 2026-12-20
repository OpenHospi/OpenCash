// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Congressus sale invoices OpenCash keeps for the booking proposal of #58, and the job that
//! reads them (docs/ARCHITECTURE.md 4.4, "Congressus-API").

use laravel::cache;
use laravel::db;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::queue::{IntoMiddleware, Queueable, job};
use laravel::time::civil::Date;
use laravel::time::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use opencash_money::Cents;

use crate::congressus::invoices::{Details, InvoiceStatus, Order, Refused, SaleInvoice};
use crate::congressus::{self, Congressus, CongressusError};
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
    /// What Congressus reports paid through Mollie.
    pub mollie_paid: Cents,
    /// What of `mollie_paid` moved off the member's relatie onto debiteuren without one.
    #[default]
    pub mollie_settled: Cents,
    /// Number, type, member, addressee, lines and payments, encrypted as record
    /// `congressus_invoices/<id>/details`.
    pub details: Vec<u8>,
    #[default]
    pub synced_at: Timestamp,
    /// Congressus' own `modified` of the invoice when OpenCash last wrote it.
    #[default]
    pub modified: Option<String>,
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
    /// The list was longer than OpenCash reads in one run; what was read is kept.
    TooLong,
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
        let mollie_paid = Cents::from_ten_thousandths(invoice.details.mollie_paid().or_abort(500)?);
        let existing = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::congressus_id.eq(invoice.id))
            .lock_for_update()
            .first()
            .await?;
        match existing {
            // NOTE: decided on #1054: an invoice whose `modified` did not change is not written.
            Some(row) if invoice.modified.is_some() && row.modified == invoice.modified => Ok(()),
            // A redaction keeps what Congressus still holds out of the details.
            Some(mut row) if row.redacted_at.is_some() => update!(row {
                invoice_date: invoice.invoice_date,
                status: invoice.status,
                price_inclusive_vat: invoice.price_inclusive_vat.ten_thousandths(),
                price_exclusive_vat: invoice.price_exclusive_vat.ten_thousandths(),
                vat: invoice.vat.ten_thousandths(),
                price_paid: invoice.price_paid.ten_thousandths(),
                price_unpaid: invoice.price_unpaid.ten_thousandths(),
                mollie_paid,
                synced_at: laravel::now().timestamp(),
                modified: invoice.modified,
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
                    mollie_paid,
                    details: encryption::encrypt(
                        vereniging,
                        &encryption::record("congressus_invoices", id, "details"),
                        &details
                    )
                    .await?,
                    synced_at: laravel::now().timestamp(),
                    modified: invoice.modified,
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
                    mollie_paid,
                    details: encryption::encrypt(
                        vereniging,
                        &encryption::record("congressus_invoices", id, "details"),
                        &details
                    )
                    .await?,
                    modified: invoice.modified,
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
    /// Queues, for every approved vereniging with a Congressus key that has not reached its
    /// read-only days, the sync whose night slot falls in the coming hour, delayed to that slot.
    ///
    /// # Errors
    ///
    /// Returns the database's or the queue's error.
    pub async fn dispatch_due() -> laravel::Result<()> {
        let today = today()?;
        let keyed = db::query!("SELECT verenigingen_with_congressus_key({today})")
            .select_as::<VerenigingId>()
            .await?;
        for vereniging in keyed {
            if let Some(wait) = congressus::due_within_the_hour(vereniging)? {
                Self { vereniging }.dispatch().delay(wait.minutes()).await?;
            }
        }

        Ok(())
    }
}

// NOTE: Congressus API v30, "Rate limiting": the `polite` middleware releases the job on a 429 and
// after an outage; each page is its own transaction and the next page is stored, so a retry
// resumes where the outage stopped and books once.
#[job(
    name = "congressus.sync",
    queue = "congressus",
    unique_for = 2.hours(),
    retry_for = 2.hours(),
    timeout = 30.minutes(),
)]
impl CongressusSync {
    fn unique_id(&self) -> VerenigingId {
        self.vereniging
    }

    fn middleware(&self) -> impl IntoMiddleware {
        congressus::polite
    }

    async fn handle(self) -> laravel::Result<()> {
        Self::run(self.vereniging).await
    }
}

impl CongressusSync {
    /// Reads the sale invoices of `vereniging` from Congressus and records how the run ended.
    ///
    /// # Errors
    ///
    /// Returns [`CongressusError::RateLimited`], and `Unreachable`, `Failed`, `Unreadable` or
    /// `Gate` after recording the outage, so the job runs again from the page it stopped at; and
    /// the database's or the key service's error.
    pub async fn run(vereniging: VerenigingId) -> laravel::Result<()> {
        let Some((api, period, since)) = vereniging
            .scope(async || {
                let Some(key) = CongressusKey::of(vereniging).await? else {
                    return Ok(None);
                };
                // NOTE: docs/ARCHITECTURE.md 4.11 ("Inactief"): a dormant vereniging has its
                // koppelingen off, so OpenCash reads nothing from Congressus for it.
                if Vereniging::find_or_fail(vereniging).await?.is_dormant()? {
                    return Ok(None);
                }
                Ok(Some((key.api().await?, open_period(vereniging).await?, since(&key)?)))
            })
            .await?
        else {
            return Ok(());
        };

        let swept = since.is_none();
        let outcome = match period {
            Some((from, to)) => read(&api, vereniging, from, to, since).await?,
            None => Ok((Vec::new(), false)),
        };
        let (result, refused) = match outcome {
            Ok((refused, false)) => (SyncOutcome::Synced, refused),
            Ok((refused, true)) => (SyncOutcome::TooLong, refused),
            Err(error @ CongressusError::RateLimited(_)) => return Err(error.into()),
            Err(CongressusError::Expired) => (SyncOutcome::Expired, Vec::new()),
            // NOTE: decided on #58 (2026-12-18): a 403 on `/sale-invoices` with a key that passed
            // its check means the administration has no financial module.
            Err(CongressusError::Refused(403)) => (SyncOutcome::NoFinancialModule, Vec::new()),
            Err(CongressusError::Refused(_)) => (SyncOutcome::Refused, Vec::new()),
            Err(
                error @ (CongressusError::Unreachable(_)
                | CongressusError::Failed(_)
                | CongressusError::Unreadable
                | CongressusError::Gate(_)),
            ) => {
                vereniging
                    .scope(async || CongressusKey::record_sync(vereniging, SyncOutcome::Unreachable, None, false).await)
                    .await?;
                return Err(error.into());
            }
        };
        vereniging
            .scope(async || CongressusKey::record_sync(vereniging, result, Some(refused), swept).await)
            .await?;

        Ok(())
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

/// The days back from the last sync that a read of changed invoices still covers, so a clock or
/// a zone that differs between Congressus and OpenCash loses nothing.
const OVERLAP_DAYS: i64 = 2;
/// How often a sync reads every invoice of the open boekjaren instead of only the changed ones.
const SWEEP_DAYS: i64 = 7;

/// The first day a sync of changed invoices reads back to; `None` when it is time for a sweep of
/// every invoice: before the first sync, or a week after the last sweep.
// NOTE: decided on #1054 (owner, 2026-12-19): daily only what changed, the full open-boekjaar
// sweep weekly, so an invoice Congressus changes without a newer `modified` is still read.
fn since(key: &CongressusKey) -> laravel::Result<Option<Date>> {
    let now = laravel::now().timestamp();
    let (Some(synced), Some(swept)) = (key.synced_at, key.swept_at) else {
        return Ok(None);
    };
    if now.duration_since(swept) >= SignedDuration::from_hours(24 * SWEEP_DAYS) {
        return Ok(None);
    }

    Ok(Some(
        synced
            .in_tz("Europe/Amsterdam")?
            .date()
            .checked_sub(OVERLAP_DAYS.days())?,
    ))
}

/// Reads the pages from `from` to `to`, up to [`congressus::MAX_PAGES`]: every invoice without
/// `since`, else the most recently changed first until a page reaches back before `since`. Each
/// page is its own transaction and the next page is stored, so a run after an outage resumes
/// there. Returns the invoices it refused and whether the list was longer than the cap, or why
/// Congressus gave no page.
///
/// # Errors
///
/// Returns the database's, the cache's or the key service's error.
async fn read(
    api: &Congressus,
    vereniging: VerenigingId,
    from: Date,
    to: Date,
    since: Option<Date>,
) -> laravel::Result<Result<(Vec<RefusedInvoice>, bool), CongressusError>> {
    let order = if since.is_some() {
        Order::ChangedFirst
    } else {
        Order::All
    };
    let resume = format!("congressus:sync:{vereniging}:{order:?}:page");
    let mut refused = Vec::new();
    let mut page: u32 = cache::get(&resume).await?.unwrap_or(1);
    loop {
        let answer = match api.sale_invoices(from, to, order, page).await {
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
        let reached = since.is_some_and(|since| answer.oldest_modified().is_some_and(|oldest| oldest < since));
        let next = match (answer.has_next, answer.next_num) {
            (true, Some(next)) if next > page && !reached => next,
            _ => {
                cache::forget(&resume).await?;
                return Ok(Ok((refused, false)));
            }
        };
        if next > congressus::MAX_PAGES {
            cache::forget(&resume).await?;
            return Ok(Ok((refused, true)));
        }
        cache::put(&resume, next, 3.hours()).await?;
        page = next;
    }
}
