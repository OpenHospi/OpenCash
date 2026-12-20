// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use laravel::auth::Authorizable;
use laravel::db::{self, TransactionOutcome};
use laravel::errors::Status;
use laravel::http::UploadedFile;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::storage::{self, NotFound};
use laravel::task;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::invalid;

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::encryption;
use crate::models::{
    AuditAction, AuditRecord, JournalEntry, JournalEntryId, LedgerPolicy, Relatie, User, UserId, VerenigingId,
};
use crate::scan::{self, ScanError};
use opencash_money::Cents;

pub mod preview;

super::id! {
    /// Identifies a document.
    DocumentId
}

/// The largest file a document may be, in kilobytes: a phone photo or an invoice fits well within.
pub const MAX_KILOBYTES: u64 = 10 * 1024;

/// The longest an upload may take to read and draw: an invoice or a scan of 20 pages takes a few
/// seconds on the server, a PDF built to draw slowly is stopped.
// NOTE: OWASP ASVS 5.0 15.2.2 and API Security Top 10 2023 API4 ("Execution timeouts"): reading
// an upload is bounded in time as well as in size and pixels.
pub const MAX_READ_TIME: Duration = Duration::from_secs(10);

/// The longest an upload waits for one of the [`Decoding`] slots before it is refused as busy.
// NOTE: OWASP ASVS 5.0 15.2.2: the wait is bounded on its own, apart from [`MAX_READ_TIME`].
pub const MAX_SLOT_WAIT: Duration = Duration::from_secs(10);

/// The slots in which uploads decode, two at once, so a burst of photos cannot take every core or
/// all the memory of the server: each decode holds at most [`preview`]'s limit in pixels. The
/// application holds one, as a service.
pub struct Decoding {
    slots: Arc<Semaphore>,
    wait: Duration,
}

impl Default for Decoding {
    fn default() -> Self {
        Self::new(2, MAX_SLOT_WAIT)
    }
}

impl Decoding {
    /// Decoding with `slots` slots and a wait of `wait` for one; the application uses two and
    /// [`MAX_SLOT_WAIT`], and a test that holds the slots itself picks its own.
    #[must_use]
    pub fn new(slots: usize, wait: Duration) -> Self {
        Self {
            slots: Arc::new(Semaphore::new(slots)),
            wait,
        }
    }

    /// Takes a slot, waiting at most the wait, [`MAX_SLOT_WAIT`] in the application.
    ///
    /// # Errors
    ///
    /// Returns [`DocumentError::Busy`] when no slot frees within the wait.
    pub async fn slot(&self) -> Result<OwnedSemaphorePermit, DocumentError> {
        task::timeout(self.wait, Arc::clone(&self.slots).acquire_owned())
            .await
            .map_err(|_| DocumentError::Busy)?
            .map_err(|error| DocumentError::Failed(Arc::new(error.into())))
    }
}

/// Why an upload is refused, or why reading it failed.
#[derive(Clone, Debug, thiserror::Error, Status)]
pub enum DocumentError {
    #[error("only a PDF, a JPEG, PNG, WebP or HEIC photo, or a UBL e-invoice is kept")]
    #[status(422)]
    Kind,
    #[error("the file cannot be read: {0}")]
    #[status(422)]
    Unreadable(#[from] preview::Unreadable),
    #[error("the document is linked to an entry already")]
    #[status(422)]
    Linked,
    #[error("every decode slot stays taken longer than OpenCash waits")]
    #[status(503)]
    Busy,
    #[error("{0}")]
    #[status(422)]
    Infected(ScanError),
    #[error("{0}")]
    #[status(503)]
    ScanUnavailable(ScanError),
    #[error("reading the upload failed: {0}")]
    #[status(500)]
    Failed(Arc<laravel::Error>),
    #[error("the e-invoice is kept already")]
    #[status(422)]
    Duplicate,
}

impl From<ScanError> for DocumentError {
    fn from(scan: ScanError) -> Self {
        match scan {
            ScanError::Infected(_) => Self::Infected(scan),
            ScanError::Unavailable(_) => Self::ScanUnavailable(scan),
        }
    }
}

impl DocumentError {
    /// The key of the message a form shows for this refusal, or `None` for a failure that is
    /// OpenCash's own.
    #[must_use]
    pub fn message(&self) -> Option<String> {
        Some(
            match self {
                Self::Unreadable(preview::Unreadable::Invoice(error)) => return Some(invoice_message(&error.kind)),
                Self::Duplicate => "invoiceDuplicate",
                Self::Kind => "documentKind",
                Self::Unreadable(preview::Unreadable::TooLarge) => "documentPixels",
                Self::Unreadable(preview::Unreadable::Locked) => "documentLocked",
                Self::Unreadable(preview::Unreadable::Slow) => "documentSlow",
                Self::Unreadable(_) => "documentUnreadable",
                Self::Linked => "documentLinked",
                Self::Busy => "documentBusy",
                Self::Infected(scan) | Self::ScanUnavailable(scan) => scan.message(),
                Self::Failed(_) => return None,
            }
            .to_owned(),
        )
    }
}

/// The key of the message for a refused e-invoice, with the term it names after a `|`.
fn invoice_message(kind: &opencash_ubl::ErrorKind) -> String {
    use opencash_ubl::ErrorKind;
    let named = |key: &str, term: &opencash_ubl::Term| format!("{key}|{} ({})", term.element, term.id);
    match kind {
        ErrorKind::Unbalanced { term, .. } => named("invoiceUnbalanced", term),
        ErrorKind::Missing(term) => named("invoiceMissing", term),
        ErrorKind::Unreadable(term) => named("invoiceUnreadable", term),
        ErrorKind::Currency(_) => "invoiceCurrency".to_owned(),
        ErrorKind::TooLarge(_) => "documentSize".to_owned(),
        ErrorKind::Xml(_) | ErrorKind::NotUbl | ErrorKind::NotEn16931 => "invoiceKind".to_owned(),
    }
}

/// A receipt, invoice or other source document of the vereniging (docs/ARCHITECTURE.md 4.10). Its
/// file and preview pages sit encrypted in the file storage; a linked one is never deleted by a user.
#[model(table = "documents")]
pub struct Document {
    pub id: DocumentId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub uploaded_by: UserId,
    #[default]
    pub uploaded_at: Timestamp,
    /// The file name the uploader gave, encrypted as record `documents/<id>/name`.
    pub name: Vec<u8>,
    /// The number of preview pages.
    pub pages: i16,
    /// The pages of the file: those of a PDF, past the previews too; one for a photo.
    pub file_pages: i16,
    /// The posted entry the document belongs to, once linked.
    pub journal_entry_id: Option<JournalEntryId>,
    /// The amount the uploader typed, in cents.
    pub cents: Option<Cents>,
    /// The date the uploader typed.
    pub dated_on: Option<Date>,
    /// The counterparty the uploader typed, encrypted as record `documents/<id>/counterparty`.
    pub counterparty: Option<Vec<u8>>,
    /// The last day the document is current, as the penningmeester set it ("Actueel tot").
    #[default]
    pub current_until: Option<Date>,
    /// Whether the document is current with no end yet ("nog lopend").
    #[default]
    pub current_open: bool,
    /// The bytes its file and preview pages take in the file storage, encrypted.
    pub stored_bytes: i64,
    /// The seller and number of an e-invoice, encrypted as record `documents/<id>/invoice_key`.
    pub invoice_key: Option<Vec<u8>>,
    /// The blind index of `invoice_key`, unique per vereniging.
    pub invoice_key_index: Option<Vec<u8>>,
}

/// The field of the blind index of an e-invoice's seller and number.
pub const INVOICE_INDEX: &str = "documents.invoice_key";

/// Until when a document is current, as the penningmeester sets it: a last day, still running, or
/// neither (current no longer than its boekjaar).
#[laravel::input]
#[validate(authenticated)]
pub struct Current {
    pub until: Option<Date>,
    pub open: bool,
}

/// What the uploader types of a document still to link, so OpenCash can propose a bank line: each
/// part is optional.
// NOTE: owner decision of 2026-12-17 on #344: the uploader types the amount and the date, both
// optional, and the counterparty too; no text recognition.
#[laravel::input]
#[validate(authenticated)]
pub struct Typed {
    #[validate(min_value(1).message("amount"))]
    pub cents: Option<i64>,
    pub date: Option<Date>,
    #[validate(max_length(200).message("counterpartyLength"))]
    pub counterparty: Option<String>,
}

/// The kind of a kept file, by which it downloads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Pdf,
    Jpeg,
    /// A received e-invoice in UBL.
    Xml,
}

impl FileKind {
    /// The media type the file downloads with.
    #[must_use]
    pub const fn media_type(self) -> &'static str {
        match self {
            Self::Pdf => "application/pdf",
            Self::Jpeg => "image/jpeg",
            Self::Xml => "application/xml",
        }
    }

    /// The extension of the file's name.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Jpeg => "jpg",
            Self::Xml => "xml",
        }
    }
}

/// What a document keeps of a received e-invoice: its amount due, date and seller, as an
/// uploader would type them, and its encrypted seller and number with their blind index.
struct Received {
    cents: Option<Cents>,
    dated_on: Date,
    counterparty: Vec<u8>,
    key: Vec<u8>,
    index: Vec<u8>,
}

impl Received {
    /// Seals what document `id` keeps of `invoice`.
    ///
    /// # Errors
    ///
    /// Returns [`DocumentError::Duplicate`] when the vereniging keeps the same invoice of the same
    /// seller already, and a [`KeyError`](encryption::KeyError).
    // NOTE: EN 16931 BT-1 identifies an invoice "within the business context" of its seller; the
    // seller is its VAT identifier (BT-31), else its legal identifier (BT-30), else its name (BT-27).
    async fn of(vereniging: VerenigingId, id: DocumentId, invoice: &opencash_ubl::Invoice) -> laravel::Result<Self> {
        let seller = &invoice.seller;
        let party = match (&seller.vat_id, &seller.legal_id) {
            (Some(vat), _) => format!("vat:{}", vat.replace(' ', "").to_uppercase()),
            (None, Some(legal)) => format!("legal:{}", legal.replace(' ', "")),
            (None, None) => format!("name:{}", seller.name.to_lowercase()),
        };
        let kind = match invoice.kind {
            opencash_ubl::Kind::Invoice => "invoice",
            opencash_ubl::Kind::CreditNote => "credit-note",
        };
        let key = format!("{kind}\n{party}\n{}", invoice.number);
        let index = encryption::blind_index(vereniging, INVOICE_INDEX, key.as_bytes()).await?;
        let kept = Document::query()
            .filter(Document::vereniging_id.eq(vereniging) & Document::invoice_key_index.eq(index.clone()))
            .exists()
            .await?;
        if kept {
            return Err(DocumentError::Duplicate.into());
        }
        let record = |column| encryption::record("documents", id, column);

        Ok(Self {
            cents: Some(invoice.payable).filter(|cents| *cents > Cents::ZERO),
            dated_on: invoice.issued_on,
            counterparty: encryption::encrypt(vereniging, &record("counterparty"), seller.name.as_bytes()).await?,
            key: encryption::encrypt(vereniging, &record("invoice_key"), key.as_bytes()).await?,
            index,
        })
    }
}

/// An upload read by [`Document::read`]: what OpenCash keeps of it, not yet stored.
pub struct ReadUpload {
    name: String,
    kept: preview::Kept,
}

/// What [`Document::read`] remembers an upload by within its request.
#[derive(Hash)]
struct Upload {
    path: PathBuf,
    kind: Option<String>,
    name: String,
}

impl Document {
    /// Reads an upload into the file and preview pages OpenCash keeps of it. A photo is encoded
    /// again; a PDF is kept as it came, with a drawn preview of its pages; a UBL e-invoice is kept
    /// as it came once its totals check out, with the pages of the PDF it embeds. Any other file is
    /// refused, so only a photo is ever encoded again. A file of a kept kind is scanned for malware
    /// before it is read.
    ///
    /// A request reads each upload once: `read_uploads` reads them before the request takes a
    /// database connection, and a later call gets that result.
    ///
    /// # Errors
    ///
    /// Returns [`DocumentError::Kind`] or [`DocumentError::Unreadable`] for a file OpenCash does
    /// not keep or cannot read within [`MAX_READ_TIME`], [`DocumentError::Infected`] or
    /// [`DocumentError::ScanUnavailable`] when the malware scan refuses it, and
    /// [`DocumentError::Failed`] when the upload's temporary file cannot be read.
    pub async fn read(file: &UploadedFile) -> Result<Arc<ReadUpload>, DocumentError> {
        let upload = Upload {
            path: file.path().to_owned(),
            kind: file.content_type().map(str::to_owned),
            name: file.client_name().to_owned(),
        };
        laravel::once_for(upload, async |upload| Self::decode(upload).await.map(Arc::new)).await
    }

    // NOTE: OWASP File Upload Cheat Sheet, "File Content Validation": the type comes from the
    // contents, and the kept file is written again by OpenCash, so nothing of the upload runs.
    async fn decode(upload: Upload) -> Result<ReadUpload, DocumentError> {
        let read: fn(Vec<u8>, Instant) -> Result<preview::Kept, preview::Unreadable> = match upload.kind.as_deref() {
            Some("application/pdf") => preview::pdf,
            Some("image/jpeg" | "image/png" | "image/webp") => |bytes, _| preview::photo(&bytes),
            Some("image/heif") => |bytes, _| preview::heic(&bytes),
            // NOTE: laravel-rust 0.4 validation.md, "Files": the bytes name XML by its declaration,
            // and only a UBL invoice or credit note of EN 16931 reads as one.
            Some("text/xml") => preview::einvoice,
            _ => return Err(DocumentError::Kind),
        };
        let failed = |error: std::io::Error| DocumentError::Failed(Arc::new(error.into()));
        let bytes = tokio::fs::read(&upload.path).await.map_err(failed)?;

        Self::decode_bytes(upload.name, read, bytes).await
    }

    /// Reads a received e-invoice into what OpenCash keeps of it, as [`Document::read`] reads an
    /// uploaded one: scanned, then read within [`MAX_READ_TIME`] in a decode slot.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Document::read`].
    pub(crate) async fn read_einvoice(name: String, bytes: Vec<u8>) -> Result<ReadUpload, DocumentError> {
        Self::decode_bytes(name, preview::einvoice, bytes).await
    }

    async fn decode_bytes(
        name: String,
        read: fn(Vec<u8>, Instant) -> Result<preview::Kept, preview::Unreadable>,
        bytes: Vec<u8>,
    ) -> Result<ReadUpload, DocumentError> {
        scan::check(&bytes).await?;
        let decoding = laravel::resolve::<Decoding>()
            .await
            .map_err(|error| DocumentError::Failed(Arc::new(error)))?
            .slot()
            .await?;
        let deadline = Instant::now() + MAX_READ_TIME;
        // The slot goes with the work, so a read that outlives the time limit still holds it
        // until it ends.
        let reading = task::spawn_blocking(move || {
            let kept = read(bytes, deadline);
            drop(decoding);
            kept
        });
        let kept = task::timeout(MAX_READ_TIME, reading)
            .await
            .map_err(|_| preview::Unreadable::Slow)?
            .map_err(|error| DocumentError::Failed(Arc::new(error.into())))??;

        Ok(ReadUpload { name, kept })
    }

    /// Keeps uploads as documents of `actor`'s vereniging, linked to `entry` when given. Every
    /// file is read before the first is kept, so a slow file holds no lock the others took. The
    /// seller of an e-invoice becomes a relatie when the penningmeester uploads it.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, or is not the penningmeester for the opening
    /// entry, a `404` for an entry of another vereniging, the errors of [`Document::read`],
    /// [`DocumentError::Duplicate`] for an e-invoice the vereniging keeps already, a
    /// [`KeyError`](encryption::KeyError), and the error of the file storage.
    pub async fn upload(
        actor: &User,
        files: &[UploadedFile],
        entry: Option<JournalEntryId>,
    ) -> laravel::Result<Vec<Self>> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        if let Some(entry) = entry {
            may_attach(actor, entry).await?;
        }
        let mut reads = Vec::with_capacity(files.len());
        for file in files {
            reads.push(Self::read(file).await?);
        }
        let mut documents = Vec::with_capacity(reads.len());
        let adds_relaties = actor.can(LedgerPolicy::configure, ()).await?;
        for read in &reads {
            documents.push(Self::keep(actor.vereniging_id, actor.id, Some(actor.id), None, read, entry).await?);
            // Only the penningmeester adds a relatie; for anyone else the booking finds it later.
            if let Some(invoice) = read.kept.invoice.as_deref()
                && adds_relaties
            {
                Relatie::for_seller(actor, &invoice.seller).await?;
            }
        }

        Ok(documents)
    }

    /// Keeps a read upload in `vereniging` as uploaded by `uploaded_by`, linked to `entry` when
    /// given, as [`Document::upload`] does once it checked who may upload; a declaratie keeps its
    /// receipt this way for every member, and a Peppol fetch an e-invoice with no one acting. The
    /// audit record names `actor` and `source`.
    ///
    /// # Errors
    ///
    /// Returns [`DocumentError::Duplicate`] for an e-invoice the vereniging keeps already, a
    /// [`KeyError`](encryption::KeyError) and the error of the file storage.
    pub(crate) async fn keep(
        vereniging: VerenigingId,
        uploaded_by: UserId,
        actor: Option<UserId>,
        source: Option<&str>,
        read: &ReadUpload,
        entry: Option<JournalEntryId>,
    ) -> laravel::Result<Self> {
        let ReadUpload { name, kept } = read;
        // The id comes first, because it is bound into every ciphertext.
        let id = db::query!("SELECT nextval('documents_id_seq')")
            .scalar::<DocumentId>()
            .await?
            .or_abort(500)?;
        let name = encryption::encrypt(
            vereniging,
            &encryption::record("documents", id, "name"),
            name.as_bytes(),
        )
        .await?;
        let invoice = match kept.invoice.as_deref() {
            Some(invoice) => Some(Received::of(vereniging, id, invoice).await?),
            None => None,
        };
        let files = kept
            .original
            .iter()
            .map(|original| ("original".to_owned(), original))
            .chain(
                kept.pages
                    .iter()
                    .enumerate()
                    .map(|(index, page)| ((index + 1).to_string(), page)),
            );
        let mut sealed = Vec::with_capacity(kept.pages.len() + 1);
        for (file, plaintext) in files {
            let bytes = encryption::encrypt(vereniging, &encryption::record("documents", id, &file), plaintext).await?;
            sealed.push((file, bytes));
        }
        let created = create!(Self {
            id,
            vereniging_id: vereniging,
            uploaded_by,
            name,
            pages: i16::try_from(kept.pages.len())?,
            file_pages: i16::try_from(kept.file_pages)?,
            journal_entry_id: entry,
            cents: invoice.as_ref().and_then(|invoice| invoice.cents),
            dated_on: invoice.as_ref().map(|invoice| invoice.dated_on),
            counterparty: invoice.as_ref().map(|invoice| invoice.counterparty.clone()),
            invoice_key: invoice.as_ref().map(|invoice| invoice.key.clone()),
            invoice_key_index: invoice.map(|invoice| invoice.index),
            stored_bytes: i64::try_from(sealed.iter().map(|(_, bytes)| bytes.len()).sum::<usize>())?,
        })
        .await;
        let document = match created {
            Err(error) if db::is_unique_violation(&error) => return Err(DocumentError::Duplicate.into()),
            created => created?,
        };
        // The storage takes no part in the transaction, so a rollback removes what it kept.
        if let Some(outcome) = db::observe_transaction() {
            let directory = document.directory();
            task::background(async move {
                if outcome.wait().await == TransactionOutcome::RolledBack {
                    storage::delete_directory(&directory).await?;
                }
                Ok(())
            })?;
        }
        for (file, bytes) in sealed {
            storage::put(&document.path(&file), bytes).await?;
        }
        AuditRecord::write(actor, AuditAction::DocumentUploaded, id.into(), source).await?;
        if entry.is_some() {
            AuditRecord::write(actor, AuditAction::DocumentLinked, id.into(), source).await?;
        }

        Ok(document)
    }

    /// Finds a document of the vereniging of `user`, who reads the books.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `user` may not read the books, and a `404` for a document of another
    /// vereniging.
    pub async fn of(user: &User, id: DocumentId) -> laravel::Result<Self> {
        user.authorize(LedgerPolicy::view, ()).await?;
        Self::query()
            .filter(Self::vereniging_id.eq(user.vereniging_id) & Self::id.eq(id))
            .first_or_fail()
            .await
    }

    /// Lists the documents of a posted entry, the first uploaded first.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn of_entry(entry: &JournalEntry) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::vereniging_id.eq(entry.vereniging_id) & Self::journal_entry_id.eq(entry.id))
            .order_by(Self::id)
            .get()
            .await
    }

    /// Counts the documents of `vereniging` without an entry.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn unlinked(vereniging: VerenigingId) -> laravel::Result<u64> {
        let count = db::query!(
            "SELECT count(*) FROM documents d
              WHERE d.vereniging_id = {vereniging} AND d.journal_entry_id IS NULL
                AND NOT EXISTS (SELECT FROM declaraties x WHERE x.vereniging_id = d.vereniging_id AND x.document_id = d.id)"
        )
        .scalar::<i64>()
        .await?
        .or_abort(500)?;

        Ok(u64::try_from(count)?)
    }

    /// Lists the receipts of declaraties that have no entry: they wait for the penningmeester, or
    /// were rejected, and stay out of Documenten.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn receipts_waiting(vereniging: VerenigingId) -> laravel::Result<HashSet<DocumentId>> {
        Ok(db::query!(
            "SELECT document_id FROM declaraties
              WHERE vereniging_id = {vereniging} AND document_id IS NOT NULL AND journal_entry_id IS NULL"
        )
        .select_as::<Receipt>()
        .await?
        .into_iter()
        .map(|receipt| receipt.document_id)
        .collect())
    }

    /// Links a document without an entry to a posted entry of the same vereniging; it stays linked.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, or is not the penningmeester for the opening
    /// entry, a `404` for a document or entry of another
    /// vereniging, and [`DocumentError::Linked`] for a document that has an entry.
    pub async fn link(actor: &User, id: DocumentId, entry: JournalEntryId) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        let vereniging = actor.vereniging_id;
        let mut document = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        if document.journal_entry_id.is_some() {
            return Err(DocumentError::Linked.into());
        }
        // A declaratie's receipt goes only to the entry its approval posts.
        let held = db::query!(
            "SELECT EXISTS (SELECT FROM declaraties WHERE vereniging_id = {vereniging} AND document_id = {id}
                              AND journal_entry_id IS DISTINCT FROM {entry})"
        )
        .scalar::<bool>()
        .await?
        .or_abort(500)?;
        if held {
            return Err(DocumentError::Linked.into());
        }
        may_attach(actor, entry).await?;
        update!(document {
            journal_entry_id: Some(entry)
        })
        .await?;

        AuditRecord::write(Some(actor.id), AuditAction::DocumentLinked, id.into(), None).await
    }

    /// Sets what the uploader typed of a document still to link: its amount, date and counterparty.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, a `404` for a document of another vereniging,
    /// [`DocumentError::Linked`] for a document that has an entry, and a [`KeyError`](encryption::KeyError).
    pub async fn describe(actor: &User, id: DocumentId, typed: Typed) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        let vereniging = actor.vereniging_id;
        let mut document = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        if document.journal_entry_id.is_some() {
            return Err(DocumentError::Linked.into());
        }
        let counterparty = match typed
            .counterparty
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
        {
            Some(name) => Some(
                encryption::encrypt(
                    vereniging,
                    &encryption::record("documents", id, "counterparty"),
                    name.as_bytes(),
                )
                .await?,
            ),
            None => None,
        };
        update!(document {
            cents: typed.cents.map(Cents::new).transpose()?,
            dated_on: typed.date,
            counterparty
        })
        .await?;

        AuditRecord::write(Some(actor.id), AuditAction::DocumentDescribed, id.into(), None).await
    }

    /// Sets until when the document `id` is current: its retention runs from the end of the
    /// boekjaar that holds that day, or waits while it still runs.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, a `404` for a document of another vereniging,
    /// and a `422` for a last day and "still running" at once.
    // NOTE: Belastingdienst, "Hoelang moet u gegevens bewaren?": the term starts once a document is
    // no longer current; docs/ARCHITECTURE.md 4.11.
    pub async fn set_current(actor: &User, id: DocumentId, current: Current) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        if current.open && current.until.is_some() {
            invalid!(until => "documentCurrentBoth");
        }
        let vereniging = actor.vereniging_id;
        let mut document = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        update!(document {
            current_until: current.until,
            current_open: current.open
        })
        .await?;

        AuditRecord::write(Some(actor.id), AuditAction::DocumentCurrentSet, id.into(), None).await
    }

    /// Decrypts the counterparty the uploader typed.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the counterparty does not decrypt for this document.
    pub async fn decrypt_counterparty(&self) -> laravel::Result<Option<String>> {
        let Some(sealed) = &self.counterparty else {
            return Ok(None);
        };
        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("documents", self.id, "counterparty"),
            sealed,
        )
        .await
        .map(Some)
    }

    /// Decrypts the file name the uploader gave.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the name does not decrypt for this document.
    pub async fn decrypt_name(&self) -> laravel::Result<String> {
        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("documents", self.id, "name"),
            &self.name,
        )
        .await
    }

    /// The document as a page shows it: its id, its name, the address of each preview page and
    /// the address of the file.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the name does not decrypt.
    pub async fn shown(&self) -> laravel::Result<serde_json::Value> {
        Ok(serde_json::json!({
            "id": self.id,
            "name": self.decrypt_name().await?,
            "pages": (1..=self.pages).map(|page| self.page_address(page)).collect::<Vec<_>>(),
            "file": self.file(),
        }))
    }

    /// The address of preview page `page`, counted from 1.
    pub fn page_address(&self, page: i16) -> String {
        format!("/documenten/{}/pagina/{page}", self.id)
    }

    /// The address that downloads the file as it is kept.
    pub fn file(&self) -> String {
        format!("/documenten/{}/bestand", self.id)
    }

    /// Decrypts preview page `number`, a JPEG, counted from 1.
    ///
    /// # Errors
    ///
    /// Returns a `404` for a page the document does not have, the error of the file storage, and
    /// a [`KeyError`](encryption::KeyError).
    pub async fn page(&self, number: i16) -> laravel::Result<Vec<u8>> {
        (1..=self.pages).contains(&number).then_some(()).or_abort(404)?;

        self.get(&number.to_string()).await
    }

    /// Decrypts the file as it is kept, with its media type: the PDF as it came, or the photo as
    /// OpenCash encoded it.
    ///
    /// # Errors
    ///
    /// Returns the error of the file storage and a [`KeyError`](encryption::KeyError).
    pub async fn original(&self) -> laravel::Result<(Vec<u8>, FileKind)> {
        // A photo keeps no original apart from its one page.
        let bytes = match self.get("original").await {
            Err(error) if error.is::<NotFound>() => self.get("1").await?,
            kept => kept?,
        };
        let kind = if self.invoice_key.is_some() {
            FileKind::Xml
        } else if preview::is_pdf(&bytes) {
            FileKind::Pdf
        } else {
            FileKind::Jpeg
        };

        Ok((bytes, kind))
    }

    /// Reads the e-invoice the document keeps, or `None` for a PDF or a photo.
    ///
    /// # Errors
    ///
    /// Returns the error of the file storage, a [`KeyError`](encryption::KeyError), and a `500`
    /// for a kept e-invoice that no longer reads, which the upload refused.
    pub async fn invoice(&self) -> laravel::Result<Option<opencash_ubl::Invoice>> {
        if self.invoice_key.is_none() {
            return Ok(None);
        }
        let bytes = self.get("original").await?;

        Ok(Some(opencash_ubl::read(&bytes).ok().or_abort(500)?))
    }

    /// Empties page `number` of the PDF as it came and replaces its preview, when it has one, with a
    /// white page of its size, and records the size the files now take; a photo's one page is its
    /// whole file.
    ///
    /// # Errors
    ///
    /// Returns a `404` for a page the document does not have, [`DocumentError::Unreadable`] for a
    /// page or PDF that does not open, a [`KeyError`](encryption::KeyError) and the error of the file storage.
    pub(crate) async fn blank_page(&self, number: i16) -> laravel::Result<()> {
        // An e-invoice is data, not pages: blanking its picture would leave the XML as it was.
        self.invoice_key.is_none().then_some(()).or_abort(404)?;
        (1..=self.file_pages).contains(&number).then_some(()).or_abort(404)?;
        let page = number.to_string();
        // A PDF page past the previews has no image to blank.
        let blank = if number <= self.pages {
            Some(preview::blank(&self.get(&page).await?).map_err(DocumentError::from)?)
        } else {
            None
        };
        match self.get("original").await {
            Err(error) if error.is::<NotFound>() => {}
            original => {
                let pdf = preview::blank_pdf_page(&original?, u32::try_from(number)?).map_err(DocumentError::from)?;
                self.put("original", &pdf).await?;
            }
        }

        if let Some(blank) = blank {
            self.put(&page, &blank).await?;
        }
        let mut stored_bytes = 0;
        for file in std::iter::once("original".to_owned()).chain((1..=self.pages).map(|page| page.to_string())) {
            stored_bytes += match storage::size(&self.path(&file)).await {
                Err(error) if error.is::<NotFound>() => 0,
                size => size?,
            };
        }
        let (vereniging, id, stored_bytes) = (self.vereniging_id, self.id, i64::try_from(stored_bytes)?);
        db::query!(
            "UPDATE documents SET stored_bytes = {stored_bytes} WHERE vereniging_id = {vereniging} AND id = {id}"
        )
        .update()
        .await?;

        Ok(())
    }

    /// Moves the stored file and preview pages to the vereniging's current data key, during a data
    /// key replacement, and returns how many moved.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) for a file neither data key opens, and the storage's error.
    pub(crate) async fn reencrypt_files(&self) -> laravel::Result<u64> {
        let limit = (MAX_KILOBYTES + 1) * 1024;
        let mut moved = 0;
        for file in std::iter::once("original".to_owned()).chain((1..=self.pages).map(|page| page.to_string())) {
            let path = self.path(&file);
            let sealed = match storage::get_with_limit(&path, limit).await {
                Err(error) if error.is::<NotFound>() => continue,
                sealed => sealed?,
            };
            if let Some(resealed) = encryption::reseal(
                self.vereniging_id,
                &encryption::record("documents", self.id, &file),
                &sealed,
            )
            .await?
            {
                storage::put(&path, resealed).await?;
                moved += 1;
            }
        }

        Ok(moved)
    }

    /// Deletes the stored file and preview pages; deleting them again succeeds.
    ///
    /// # Errors
    ///
    /// Returns the storage's error.
    pub(crate) async fn delete_files(&self) -> laravel::Result<()> {
        storage::delete_directory(&self.directory()).await
    }

    fn directory(&self) -> String {
        format!("documents/{}/{}", self.vereniging_id, self.id)
    }

    async fn put(&self, file: &str, plaintext: &[u8]) -> laravel::Result<()> {
        let sealed = encryption::encrypt(
            self.vereniging_id,
            &encryption::record("documents", self.id, file),
            plaintext,
        )
        .await?;

        storage::put(&self.path(file), sealed).await
    }

    async fn get(&self, file: &str) -> laravel::Result<Vec<u8>> {
        let limit = (MAX_KILOBYTES + 1) * 1024;
        let sealed = storage::get_with_limit(&self.path(file), limit).await?;

        encryption::decrypt(
            self.vereniging_id,
            &encryption::record("documents", self.id, file),
            &sealed,
        )
        .await
    }

    fn path(&self, file: &str) -> String {
        format!("{}/{file}", self.directory())
    }
}

#[derive(db::FromRow)]
struct Receipt {
    document_id: DocumentId,
}

/// Checks that `entry` is a posted entry of `actor`'s vereniging, and that `actor` is the
/// penningmeester when it is the opening entry, which only the penningmeester enters.
async fn may_attach(actor: &User, entry: JournalEntryId) -> laravel::Result<()> {
    let entry = JournalEntry::query()
        .filter(JournalEntry::vereniging_id.eq(actor.vereniging_id) & JournalEntry::id.eq(entry))
        .first_or_fail()
        .await?;
    if entry.opening {
        actor.authorize(LedgerPolicy::configure, ()).await?;
    }

    Ok(())
}
