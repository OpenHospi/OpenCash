// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Documenten: the documents still to link and the archive of every document of the vereniging
//! (docs/ARCHITECTURE.md 4.10).

use std::collections::{HashMap, HashSet};

use laravel::auth::{Authenticated, Authorizable};
use laravel::db;
use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::http::handlers::language::Locale;
use crate::http::handlers::{home, journal_entries, te_verwerken};
use crate::models::retention::Retention;
use crate::models::{
    BankLine, BankLineId, Boekjaar, BoekjaarId, Boekjaren, Document, DocumentError, JournalEntry, JournalEntryId,
    JournalLine, Kostenplaats, KostenplaatsId, LedgerPolicy, Typed, User,
};

/// Whether the archive shows linked documents, documents without an entry, or both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Gekoppeld,
    Los,
}

/// Narrows the archive: a boekjaar, a status, a kostenplaats, a date range, an amount and a text in
/// the file name or the description of the entry.
#[laravel::query]
pub struct ArchiveQuery {
    boekjaar: Option<BoekjaarId>,
    status: Option<Status>,
    kostenplaats: Option<KostenplaatsId>,
    van: Option<Date>,
    tot: Option<Date>,
    /// The total of the entry, in cents.
    bedrag: Option<i64>,
    zoek: Option<String>,
    /// A text in the counterparty: the one the uploader typed, or the bank line's.
    tegenpartij: Option<String>,
}

// NOTE: laravel-rust 0.4 validation.md, "Files": `mimes` checks the contents, never the name.
/// The files of one upload, each a PDF or a photo.
#[laravel::input]
#[validate(authenticated)]
pub struct Upload {
    #[validate(
        required.message("required"),
        max_items(5).message("documentCount"),
        mimes("pdf", "jpg", "png", "webp", "heif").message("documentKind"),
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
    cents: i64,
    kostenplaatsen: Vec<KostenplaatsId>,
    /// The counterparty of the bank line booked in the entry.
    counterparty: Option<String>,
    /// Until when its documents are kept, and what sets it.
    retention: Retention,
    /// Whether its boekjaar is deleted and kept the entry for a document still current, so no
    /// page shows the entry itself.
    outside: bool,
}

/// Lists the documents without an entry and the archive, filtered.
pub async fn index(
    Authenticated(user): Authenticated<User>,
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
    let search = query
        .zoek
        .as_deref()
        .map(str::trim)
        .filter(|search| !search.is_empty())
        .map(str::to_lowercase);

    let counterparty_search = query
        .tegenpartij
        .as_deref()
        .map(str::trim)
        .filter(|search| !search.is_empty())
        .map(str::to_lowercase);
    // The bank lines a document may be linked through, for the penningmeester who books them.
    let can_link = user.can(LedgerPolicy::configure, ()).await?;
    let waiting = if can_link {
        BankLine::waiting(vereniging).await?
    } else {
        Vec::new()
    };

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
                "pages": document.pages,
                "cents": document.cents,
                "datedOn": document.dated_on,
                "counterparty": typed,
                "proposal": proposed(document, uploaded_on, &waiting)?,
            }));
        }
        let shown = (entry.is_some_and(|entry| entry.outside)
            || (boekjaar.starts_on..=boekjaar.ends_on).contains(&date))
            && query
                .status
                .is_none_or(|status| (status == Status::Gekoppeld) == entry.is_some())
            && query.van.is_none_or(|van| date >= van)
            && query.tot.is_none_or(|tot| date <= tot)
            && query
                .kostenplaats
                .is_none_or(|wanted| entry.is_some_and(|entry| entry.kostenplaatsen.contains(&wanted)))
            && query
                .bedrag
                .is_none_or(|cents| entry.is_some_and(|entry| entry.cents == cents))
            && counterparty_search.as_deref().is_none_or(|search| {
                counterparty
                    .as_deref()
                    .is_some_and(|name| name.to_lowercase().contains(search))
            })
            && search.as_deref().is_none_or(|search| {
                name.to_lowercase().contains(search)
                    || entry.is_some_and(|entry| {
                        entry.description.to_lowercase().contains(search) || entry.number.contains(search)
                    })
            });
        if shown {
            archive.push(json!({
                "id": document.id,
                "name": name,
                "date": date,
                "cents": entry.map(|entry| entry.cents),
                "counterparty": counterparty,
                "kostenplaats": entry
                    .and_then(|entry| entry.kostenplaatsen.first())
                    .and_then(|id| names.get(id)),
                "entry": entry.map(|entry| json!({
                    "id": (!entry.outside).then_some(entry.entry.id),
                    "number": entry.number,
                })),
                "kept": entry.map(|entry| entry.retention),
                "current": json!({ "until": document.current_until, "open": document.current_open }),
            }));
        }
    }

    Ok(inertia::render(
        "Documenten/Index",
        props! {
            shell => home::shell(&user).await?,
            canBook => user.can(LedgerPolicy::book, ()).await?,
            boekjaren => boekjaren
                .all
                .iter()
                .map(|boekjaar| json!({ "id": boekjaar.id, "label": boekjaar.label() }))
                .collect::<Vec<_>>(),
            boekjaar => boekjaar.id,
            kostenplaatsen => kostenplaatsen(&names),
            filters => json!({
                "status": query.status,
                "kostenplaats": query.kostenplaats,
                "van": query.van,
                "tot": query.tot,
                "bedrag": query.bedrag,
                "zoek": query.zoek,
                "tegenpartij": query.tegenpartij,
            }),
            inbox,
            archive,
            // What the penningmeester links a document through: the waiting bank lines and what
            // each may book against; null for everyone else.
            bank => if can_link {
                json!({
                    "lines": te_verwerken::lines(vereniging, &waiting, &HashMap::new()).await?,
                    "ledgerAccounts": te_verwerken::ledger_accounts(vereniging, english).await?,
                    "kostenplaatsen": journal_entries::kostenplaatsen(vereniging).await?,
                    "subkostenplaatsen": journal_entries::subkostenplaatsen(vereniging).await?,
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
    let kept: HashSet<JournalEntryId> =
        db::query!("SELECT journal_entry_id FROM kept_entries WHERE vereniging_id = {vereniging}")
            .select_as::<JournalEntryId>()
            .await?
            .into_iter()
            .collect();
    let mut found = HashMap::with_capacity(entries.len());
    for entry in entries {
        let in_app = boekjaren.all.iter().find(|boekjaar| boekjaar.id == entry.boekjaar_id);
        let outside = in_app.is_none();
        let deleted;
        let boekjaar = match in_app {
            Some(boekjaar) => boekjaar,
            None if kept.contains(&entry.id) => {
                deleted = Boekjaar::query()
                    .filter(Boekjaar::vereniging_id.eq(vereniging) & Boekjaar::id.eq(entry.boekjaar_id))
                    .first_or_fail()
                    .await?;
                &deleted
            }
            // NOTE: docs/ARCHITECTURE.md 4.11: in its export year a boekjaar is on no page.
            None => continue,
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
                cents: 0,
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
        if line.amount > 0 {
            linked.cents = linked.cents.checked_add(line.amount).or_abort(500)?;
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
    for line in waiting.iter().filter(|line| line.cents.checked_abs() == Some(cents)) {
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
