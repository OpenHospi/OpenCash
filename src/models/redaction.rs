// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Redactions: a personal-data item taken out of a posted entry or one of its documents while the
//! booking stays, as artikel 7 of the verwerkersovereenkomst promises.

use laravel::auth::Authorizable;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::encryption;
use crate::models::{
    AuditAction, AuditRecord, CongressusInvoice, Declaratie, Document, DocumentId, JournalEntry, JournalEntryId,
    LedgerPolicy, MollieTransaction, User, UserId, VerenigingId,
};

super::id! {
    /// Identifies a redaction.
    RedactionId
}

/// The text a redacted field holds from then on.
pub const REDACTED: &str = "[verwijderd]";

/// What a redaction takes out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RedactedPart {
    /// The description of the entry.
    Description,
    /// The reason of a correction or an overridden warning.
    Reason,
    /// The file name of a document.
    Name,
    /// The counterparty typed with a document.
    Counterparty,
    /// One page of a document.
    Page,
}

/// Why an item had to go.
// NOTE: AVG art. 5 lid 1 onder c and art. 17; verwerkersovereenkomst art. 7 lid 1 names the law, a
// court and the Autoriteit Persoonsgegevens, and an item the bookkeeping does not need.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RedactionGround {
    Wet,
    Rechter,
    AutoriteitPersoonsgegevens,
    NietNodig,
}

/// A personal-data item taken out of a posted entry or its document. It names the item and why,
/// never what was removed.
#[model(table = "redactions")]
pub struct Redaction {
    pub id: RedactionId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub journal_entry_id: JournalEntryId,
    pub document_id: Option<DocumentId>,
    pub part: RedactedPart,
    pub page: Option<i16>,
    pub ground: RedactionGround,
    pub redacted_by: UserId,
    #[default]
    pub redacted_at: Timestamp,
    /// The transaction that wrote it, the only one in which the item it names may change.
    #[default]
    pub txid: i64,
}

/// The item the penningmeester takes out, and why.
#[laravel::input]
#[validate(authenticated)]
pub struct NewRedaction {
    #[validate(required.message("required"), invalid = "required")]
    pub part: RedactedPart,
    pub document: Option<DocumentId>,
    pub page: Option<i16>,
    #[validate(required.message("required"), invalid = "required")]
    pub ground: RedactionGround,
}

impl Redaction {
    /// Takes an item out of posted entry `entry`: a text becomes [`REDACTED`], a page a blank page
    /// of its size. The description goes from every row that holds a copy of it: the declaratie,
    /// the Mollie movement and the Congressus invoice the entry booked; the bank line stays as the
    /// bank sent it. Amounts, accounts, dates and lines stay as posted. The database
    /// lets an entry or document text change only to a sealed value of the length of [`REDACTED`],
    /// and a copy only in the redaction's transaction. The redaction and its audit record are
    /// written in the same transaction, before the file changes.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` for an entry, document or
    /// page of no entry of the actor's vereniging, a validation error on `part` for an item that is
    /// not there or was taken out before, a [`KeyError`](crate::encryption::KeyError), and the error
    /// of the file storage.
    // NOTE: AVG art. 17 lid 1 and BW 2:10 lid 3: the item goes, the booking the bewaarplicht keeps
    // stays; the database checks that only the redacted column changed.
    pub async fn make(actor: &User, source: &str, entry: JournalEntryId, form: NewRedaction) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let mut entry = JournalEntry::query()
            .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::id.eq(entry))
            .lock_for_update()
            .first_or_fail()
            .await?;
        let on_document = matches!(
            form.part,
            RedactedPart::Name | RedactedPart::Counterparty | RedactedPart::Page
        );
        let document = match (on_document, form.document) {
            (true, Some(id)) => Some(
                Document::query()
                    .filter(
                        Document::vereniging_id.eq(vereniging)
                            & Document::id.eq(id)
                            & Document::journal_entry_id.eq(entry.id),
                    )
                    .lock_for_update()
                    .first_or_fail()
                    .await?,
            ),
            (true, None) => invalid!(document => "required"),
            (false, _) => None,
        };
        let page = match (form.part, &document) {
            (RedactedPart::Page, Some(document)) => {
                let page = form.page.or_abort(422)?;
                (1..=document.file_pages).contains(&page).then_some(()).or_abort(404)?;
                Some(page)
            }
            _ => None,
        };
        let there = match form.part {
            RedactedPart::Reason => entry.reason.is_some(),
            RedactedPart::Counterparty => document
                .as_ref()
                .is_some_and(|document| document.counterparty.is_some()),
            _ => true,
        };
        let before = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::journal_entry_id.eq(entry.id) & Self::part.eq(form.part))
            .get()
            .await?
            .into_iter()
            .any(|redaction| redaction.document_id == form.document.filter(|_| on_document) && redaction.page == page);
        if !there || before {
            invalid!(part => "redacted");
        }
        let redaction = create!(Self {
            journal_entry_id: entry.id,
            document_id: document.as_ref().map(|document| document.id),
            part: form.part,
            page,
            ground: form.ground,
            redacted_by: actor.id,
        })
        .await?;
        // The storage takes no part in the transaction, so the audit record comes before the file.
        AuditRecord::write(
            Some(actor.id),
            AuditAction::PersonalDataRedacted,
            redaction.id.into(),
            Some(source),
        )
        .await?;
        let sealed = async |record: String| encryption::encrypt(vereniging, &record, REDACTED.as_bytes()).await;
        match form.part {
            RedactedPart::Description => {
                let text = sealed(encryption::record("journal_entries", entry.id, "description")).await?;
                update!(entry { description: text }).await?;
                // The declaratie booked by this entry holds the same text.
                let declaratie = Declaratie::query()
                    .filter(Declaratie::vereniging_id.eq(vereniging) & Declaratie::journal_entry_id.eq(entry.id))
                    .first()
                    .await?;
                if let Some(mut declaratie) = declaratie {
                    let text = sealed(encryption::record("declaraties", declaratie.id, "description")).await?;
                    update!(declaratie { description: text }).await?;
                }
                // So do the Mollie movement and the Congressus invoice it booked. The bank line and
                // its statement stay as the bank sent them, kept under BW 2:10 (AVG art. 17 lid 3
                // onder b).
                MollieTransaction::redact(vereniging, entry.id).await?;
                CongressusInvoice::redact(vereniging, entry.id).await?;
            }
            RedactedPart::Reason => {
                let text = sealed(encryption::record("journal_entries", entry.id, "reason")).await?;
                update!(entry { reason: Some(text) }).await?;
            }
            RedactedPart::Name => {
                let mut document = document.or_abort(500)?;
                let text = sealed(encryption::record("documents", document.id, "name")).await?;
                update!(document { name: text }).await?;
            }
            RedactedPart::Counterparty => {
                let mut document = document.or_abort(500)?;
                let text = sealed(encryption::record("documents", document.id, "counterparty")).await?;
                update!(document {
                    counterparty: Some(text)
                })
                .await?;
            }
            RedactedPart::Page => document.or_abort(500)?.blank_page(page.or_abort(500)?).await?,
        }
        Ok(redaction)
    }

    /// Lists the redactions of a posted entry, the oldest first.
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
}
