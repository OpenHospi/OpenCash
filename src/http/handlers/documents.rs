// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Documenten: the documents still to link and the archive of every document of the vereniging
//! (docs/ARCHITECTURE.md 4.10).

use std::collections::{HashMap, HashSet};

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::{Field, RuleError, ValidationRule, invalid};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::io::AsyncReadExt;

use crate::http::handlers::{journal_entries, te_verwerken};
use crate::http::table::{self, Dir, Facet, TableQuery};
use crate::models::Locale;
use crate::models::retention::Retention;
use crate::models::{
    Asset, BankLine, BankLineId, Boekjaar, BoekjaarId, Boekjaren, Document, DocumentError, JournalEntry,
    JournalEntryId, JournalLine, Kostenplaats, KostenplaatsId, LedgerPolicy, Typed, User,
};
use opencash_money::Cents;

/// Whether the archive shows linked documents, documents without an entry, or both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Gekoppeld,
    Los,
}

/// Narrows the archive: a boekjaar, the sort, the facets status and kostenplaats, and a date range
/// and an amount, each a control of its own.
#[laravel::query]
pub struct ArchiveQuery {
    pub boekjaar: Option<BoekjaarId>,
    #[default]
    pub sort: Sort,
    #[default]
    pub status: Vec<Status>,
    #[default]
    pub kostenplaats: Vec<KostenplaatsId>,
    pub van: Option<Date>,
    pub tot: Option<Date>,
    /// The total of the entry, in cents.
    pub bedrag: Option<i64>,
}

/// The columns the archive sorts on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum Sort {
    #[default]
    Datum,
    Naam,
    Kostenplaats,
    Bedrag,
}

/// Passes a file whose contents are a PDF, a photo or XML, or text that opens with the root of a
/// UBL invoice or credit note, as an e-invoice without its XML declaration does.
// NOTE: laravel-rust 0.4 validation.md, "Files": `mimes` checks the contents, never the name, and
// knows XML only by its declaration, which XML 1.0 section 2.8 makes optional; the e-invoice
// reader refuses any XML but a UBL invoice or credit note of EN 16931.
struct DocumentOrInvoice;

/// How much of an undetected file is read to find its root element.
const ROOT_LOOKAHEAD: u64 = 64 * 1024;

impl ValidationRule for DocumentOrInvoice {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(value) = field.value else { return Ok(()) };
        let files = match value.as_array() {
            Some(items) => items.iter().filter_map(|item| item.as_file()).collect(),
            None => value.as_file().into_iter().collect::<Vec<_>>(),
        };
        for file in files {
            let kept = match file.extension() {
                Some(kind) => ["pdf", "jpg", "png", "webp", "heif", "xml"].contains(&kind),
                None => {
                    let mut head = Vec::new();
                    tokio::fs::File::open(file.path())
                        .await?
                        .take(ROOT_LOOKAHEAD)
                        .read_to_end(&mut head)
                        .await?;
                    opencash_ubl::opens_as_ubl(&head)
                }
            };
            if !kept {
                return Err(field.reject("documentOrInvoiceKind"));
            }
        }
        Ok(())
    }
}

/// The files of one upload, each a PDF, a photo or a received e-invoice.
#[laravel::input]
#[validate(authenticated)]
pub struct Upload {
    #[validate(
        required.message("required"),
        max_items(5).message("documentCount"),
        DocumentOrInvoice,
        max_kilobytes(10240).message("documentSize")
    )]
    pub files: Vec<UploadedFile>,
    /// The amount in cents the uploader typed, for each file.
    #[validate(min_value(1).message("amount"))]
    pub cents: Option<i64>,
    pub date: Option<Date>,
    #[validate(max_length(200).message("counterpartyLength"))]
    pub counterparty: Option<String>,
}

/// What the archive shows of an entry.
struct Linked {
    entry: JournalEntry,
    number: String,
    description: String,
    cents: Cents,
    kostenplaatsen: Vec<KostenplaatsId>,
    /// The counterparty of the bank line booked in the entry.
    counterparty: Option<String>,
    /// Until when its documents are kept, and what sets it.
    retention: Retention,
    /// Whether its boekjaar is deleted and kept the entry for a document still current, so no
    /// page shows the entry itself.
    outside: bool,
}

/// Lists the documents without an entry, and the archive as a data table: searched on the file
/// name, the counterparty and the entry, narrowed by status, kostenplaats, dates and amount.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(table): Query<TableQuery>,
    Query(query): Query<ArchiveQuery>,
    request: Request,
) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let english = matches!(Locale::of(&request), Locale::En);
    let vereniging = user.vereniging_id;
    let boekjaren = Boekjaren::of(vereniging, query.boekjaar).await?;
    let boekjaar = boekjaren.shown();
    let mut documents = Document::query()
        .filter(Document::vereniging_id.eq(vereniging))
        .order_by(Document::id.desc())
        .get()
        .await?;
    let receipts = Document::receipts_waiting(vereniging).await?;
    documents.retain(|document| !receipts.contains(&document.id));
    let linked = linked(&user, &boekjaren, &documents).await?;
    let names = Kostenplaats::labels(vereniging).await?;
    // The bank lines a document may be linked through, for the penningmeester who books them.
    let can_link = user.can(LedgerPolicy::configure, ()).await?;
    let waiting = if can_link {
        BankLine::waiting(vereniging).await?
    } else {
        Vec::new()
    };

    let wanted = table.search().map(str::to_lowercase);
    // The facet's value for a document whose entry names no kostenplaats; no kostenplaats has id 0.
    let zonder = KostenplaatsId::from(0);
    let mut options: Vec<KostenplaatsId> = names.keys().copied().collect();
    options.sort_by_key(|id| &names[id]);
    options.push(zonder);
    let mut kostenplaats = Facet::new(query.kostenplaats, options);
    let mut status = Facet::of(query.status);
    let mut inbox = Vec::new();
    let mut archive = Vec::new();
    for document in &documents {
        let entry = match document.journal_entry_id {
            // A document of an entry no page shows any more stays out of both lists.
            Some(id) => match linked.get(&id) {
                Some(entry) => Some(entry),
                None => continue,
            },
            None => None,
        };
        let uploaded_on = document.uploaded_at.in_tz("Europe/Amsterdam")?.date();
        let date = entry.map_or(uploaded_on, |entry| entry.entry.booked_on);
        let name = document.decrypt_name().await?;
        let typed = document.decrypt_counterparty().await?;
        let counterparty = typed
            .clone()
            .or_else(|| entry.and_then(|entry| entry.counterparty.clone()));
        if entry.is_none() {
            inbox.push(json!({
                "id": document.id,
                "name": name,
                "date": uploaded_on,
                "pages": (1..=document.pages).map(|page| document.page_address(page)).collect::<Vec<_>>(),
                "file": document.file(),
                "cents": document.cents,
                "datedOn": document.dated_on,
                "counterparty": typed,
                "proposal": proposed(document, uploaded_on, &waiting)?,
            }));
        }
        if !(entry.is_some_and(|entry| entry.outside) || (boekjaar.starts_on..=boekjaar.ends_on).contains(&date)) {
            continue;
        }
        if query.van.is_some_and(|van| date < van)
            || query.tot.is_some_and(|tot| date > tot)
            || query
                .bedrag
                .is_some_and(|cents| entry.is_none_or(|entry| entry.cents.get() != cents))
            || wanted.as_deref().is_some_and(|wanted| {
                !name.to_lowercase().contains(wanted)
                    && !counterparty
                        .as_deref()
                        .is_some_and(|name| name.to_lowercase().contains(wanted))
                    && !entry.is_some_and(|entry| {
                        entry.description.to_lowercase().contains(wanted) || entry.number.contains(wanted)
                    })
            })
        {
            continue;
        }
        let state = [if entry.is_some() {
            Status::Gekoppeld
        } else {
            Status::Los
        }];
        let places = match entry {
            Some(entry) if !entry.kostenplaatsen.is_empty() => entry.kostenplaatsen.clone(),
            _ => vec![zonder],
        };
        let keeps = [status.keeps(&state), kostenplaats.keeps(&places)];
        if table::others(&keeps, 0) {
            status.count(&state);
        }
        if table::others(&keeps, 1) {
            kostenplaats.count(&places);
        }
        if !keeps.iter().all(|keeps| *keeps) {
            continue;
        }
        let place = entry
            .and_then(|entry| entry.kostenplaatsen.first())
            .and_then(|id| names.get(id))
            .cloned();
        archive.push((
            (
                date,
                name.to_lowercase(),
                place.clone(),
                entry.map(|entry| entry.cents.get()),
            ),
            json!({
                "id": document.id,
                "name": name,
                "file": document.file(),
                "date": date,
                "cents": entry.map(|entry| entry.cents),
                "counterparty": counterparty,
                "kostenplaats": place,
                "entry": entry.map(|entry| json!({
                    "id": (!entry.outside).then_some(entry.entry.id),
                    "number": entry.number,
                })),
                "kept": entry.map(|entry| entry.retention),
                "current": json!({ "until": document.current_until, "open": document.current_open }),
            }),
        ));
    }
    let sorted = table.sorted(query.sort, Dir::Desc);
    match sorted.column {
        Sort::Datum => sorted.sort_by(&mut archive, |row| row.0.0),
        Sort::Naam => sorted.sort_by(&mut archive, |row| table::natural(&row.0.1)),
        Sort::Kostenplaats => sorted.sort_by(&mut archive, |row| row.0.2.as_deref().map(table::natural)),
        Sort::Bedrag => sorted.sort_by(&mut archive, |row| row.0.3),
    }
    let facets = serde_json::Map::from_iter([
        ("status".to_owned(), status.json()),
        ("kostenplaats".to_owned(), kostenplaats.json()),
    ]);
    let archive: Vec<Value> = archive.into_iter().map(|(_, row)| row).collect();
    let (archive, state) = table.page(archive, &sorted, facets)?;

    Ok(inertia::render(
        "Documenten/Index",
        props! {
            canBook => user.can(LedgerPolicy::book, ()).await?,
            kostenplaatsen => kostenplaatsen(&names),
            range => json!({ "van": query.van, "tot": query.tot, "bedrag": query.bedrag }),
            inbox,
            archive,
            table => state,
            // What the penningmeester links a document through: the waiting bank lines and what
            // each may book against; null for everyone else.
            bank => if can_link {
                json!({
                    "lines": te_verwerken::lines(vereniging, &waiting, &HashMap::new()).await?,
                    "ledgerAccounts": te_verwerken::ledger_accounts(vereniging, english).await?,
                    "kostenplaatsen": journal_entries::kostenplaatsen(vereniging).await?,
                    "subkostenplaatsen": journal_entries::subkostenplaatsen(vereniging).await?,
                    "relaties": journal_entries::relaties(vereniging).await?,
                    "assetSettings": Asset::settings(vereniging).await?,
                })
            } else {
                Value::Null
            },
        },
    ))
}

/// Keeps each uploaded file as a document without an entry.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(upload): Valid<Upload>,
) -> laravel::Result<Redirect> {
    let typed = upload.cents.is_some()
        || upload.date.is_some()
        || upload
            .counterparty
            .as_deref()
            .is_some_and(|name| !name.trim().is_empty());
    for document in kept(Document::upload(&user, &upload.files, None).await)? {
        if typed {
            let details = Typed {
                cents: upload.cents,
                date: upload.date,
                counterparty: upload.counterparty.clone(),
            };
            Document::describe(&user, document.id, details).await?;
        }
    }

    Ok(Redirect::back())
}

/// Turns a file OpenCash does not keep into an error on the upload's field.
///
/// # Errors
///
/// Returns the validation error, or the other error unchanged.
pub fn kept<T>(result: Result<T, impl Into<laravel::Error>>) -> laravel::Result<T> {
    let error = match result {
        Ok(value) => return Ok(value),
        Err(error) => error.into(),
    };
    match error.downcast_ref::<DocumentError>().and_then(DocumentError::message) {
        Some(message) => invalid!(files => message),
        None => Err(error),
    }
}

/// Turns a document another entry took meanwhile into an error on the form's `document` field.
///
/// # Errors
///
/// Returns the validation error, or the other error unchanged.
pub fn linked_meanwhile<T>(result: laravel::Result<T>) -> laravel::Result<T> {
    match result {
        Err(error) if matches!(error.downcast_ref::<DocumentError>(), Some(DocumentError::Linked)) => {
            invalid!(document => "documentLinked")
        }
        result => result,
    }
}

/// Loads the entries the documents are linked to, with their number, description, total and
/// kostenplaatsen.
async fn linked(
    user: &User,
    boekjaren: &Boekjaren,
    documents: &[Document],
) -> laravel::Result<HashMap<JournalEntryId, Linked>> {
    let vereniging = user.vereniging_id;
    let ids: Vec<JournalEntryId> = documents
        .iter()
        .filter_map(|document| document.journal_entry_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let entries = JournalEntry::query()
        .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::id.is_in(&ids))
        .get()
        .await?;
    let mut found = HashMap::with_capacity(entries.len());
    for entry in entries {
        // An entry outside the boekjaren that remain is one a deleted boekjaar kept.
        let in_app = boekjaren.all.iter().find(|boekjaar| boekjaar.id == entry.boekjaar_id);
        let outside = in_app.is_none();
        let deleted;
        let boekjaar = match in_app {
            Some(boekjaar) => boekjaar,
            None => {
                deleted = Boekjaar::query()
                    .filter(Boekjaar::vereniging_id.eq(vereniging) & Boekjaar::id.eq(entry.boekjaar_id))
                    .first_or_fail()
                    .await?;
                &deleted
            }
        };
        let number = boekjaar.entry_number(entry.number);
        let description = entry.decrypt_description().await?;
        let retention = Retention::of(&entry, boekjaar.ends_on).await?;
        found.insert(
            entry.id,
            Linked {
                entry,
                number,
                description,
                cents: Cents::ZERO,
                kostenplaatsen: Vec::new(),
                counterparty: None,
                retention,
                outside,
            },
        );
    }
    let shown: Vec<JournalEntryId> = found.keys().copied().collect();
    let lines = JournalLine::query()
        .filter(JournalLine::vereniging_id.eq(vereniging) & JournalLine::journal_entry_id.is_in(&shown))
        .order_by(JournalLine::id)
        .get()
        .await?;
    let booked: Vec<Option<JournalEntryId>> = shown.iter().copied().map(Some).collect();
    for line in BankLine::query()
        .filter(BankLine::vereniging_id.eq(vereniging) & BankLine::journal_entry_id.is_in(&booked))
        .get()
        .await?
    {
        if let Some(linked) = line.journal_entry_id.and_then(|id| found.get_mut(&id)) {
            linked.counterparty = line.decrypt_details().await?.counterparty;
        }
    }
    for line in lines {
        let linked = found.get_mut(&line.journal_entry_id).or_abort(500)?;
        if line.amount > Cents::ZERO {
            linked.cents = linked.cents.checked_add(line.amount)?;
        }
        if let Some(place) = line.kostenplaats_id
            && !linked.kostenplaatsen.contains(&place)
        {
            linked.kostenplaatsen.push(place);
        }
    }

    Ok(found)
}

/// Proposes the waiting bank line for a document still to link: the one whose amount is the typed
/// amount, nearest to the typed date or else the upload day, the oldest first on a tie.
// NOTE: docs/ARCHITECTURE.md 4.10: OpenCash proposes a bank line "op bedrag en datum"; the nearest
// date wins, as no source sets how near it must be.
fn proposed(document: &Document, uploaded_on: Date, waiting: &[BankLine]) -> laravel::Result<Option<BankLineId>> {
    let Some(cents) = document.cents else {
        return Ok(None);
    };
    let near = document.dated_on.unwrap_or(uploaded_on);
    let mut best: Option<(i32, BankLineId)> = None;
    for line in waiting.iter().filter(|line| line.cents.magnitude().cents() == cents) {
        let days = near.since(line.booked_on).ok().or_abort(500)?.get_days().abs();
        if best.is_none_or(|(nearest, _)| days < nearest) {
            best = Some((days, line.id));
        }
    }

    Ok(best.map(|(_, id)| id))
}

/// The kostenplaatsen for the filter, by number.
fn kostenplaatsen(names: &HashMap<KostenplaatsId, String>) -> Vec<Value> {
    let mut list: Vec<(&KostenplaatsId, &String)> = names.iter().collect();
    list.sort_by(|a, b| a.1.cmp(b.1));
    list.into_iter()
        .map(|(id, label)| json!({ "value": id.to_string(), "label": label }))
        .collect()
}
