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
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::http::handlers::home;
use crate::models::{
    BoekjaarId, Boekjaren, Document, DocumentError, JournalEntry, JournalEntryId, JournalLine, Kostenplaats,
    KostenplaatsId, LedgerPolicy, User,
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
}

// NOTE: laravel-rust 0.4 validation.md, "Files": `mimes` checks the contents, never the name.
/// The files of one upload, each a PDF or a photo.
#[laravel::input]
#[validate(authenticated)]
pub struct Upload {
    #[validate(
        required.message("required"),
        max_items(5).message("documentCount"),
        mimes("pdf", "jpg", "png", "webp").message("documentKind"),
        max_kilobytes(10240).message("documentSize")
    )]
    pub files: Vec<UploadedFile>,
}

/// What the archive shows of an entry.
struct Linked {
    entry: JournalEntry,
    number: String,
    description: String,
    cents: i64,
    kostenplaatsen: Vec<KostenplaatsId>,
}

/// Lists the documents without an entry and the archive, filtered.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<ArchiveQuery>,
) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let boekjaren = Boekjaren::of(vereniging, query.boekjaar).await?;
    let boekjaar = boekjaren.shown();
    let documents = Document::query()
        .filter(Document::vereniging_id.eq(vereniging))
        .order_by(Document::id.desc())
        .get()
        .await?;
    let linked = linked(&user, &boekjaren, &documents).await?;
    let names = Kostenplaats::labels(vereniging).await?;
    let search = query
        .zoek
        .as_deref()
        .map(str::trim)
        .filter(|search| !search.is_empty())
        .map(str::to_lowercase);

    let mut inbox = Vec::new();
    let mut archive = Vec::new();
    for document in &documents {
        let entry = document.journal_entry_id.and_then(|id| linked.get(&id));
        let uploaded_on = document.uploaded_at.in_tz("Europe/Amsterdam")?.date();
        let date = entry.map_or(uploaded_on, |entry| entry.entry.booked_on);
        let name = document.decrypt_name().await?;
        if entry.is_none() {
            inbox.push(json!({ "id": document.id, "name": name, "date": uploaded_on, "pages": document.pages }));
        }
        let shown = (boekjaar.starts_on..=boekjaar.ends_on).contains(&date)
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
                "kostenplaats": entry
                    .and_then(|entry| entry.kostenplaatsen.first())
                    .and_then(|id| names.get(id)),
                "entry": entry.map(|entry| json!({ "id": entry.entry.id, "number": entry.number })),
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
            }),
            inbox,
            archive,
        },
    ))
}

/// Keeps each uploaded file as a document without an entry.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(upload): Valid<Upload>,
) -> laravel::Result<Redirect> {
    for file in &upload.files {
        kept(Document::upload(&user, file, None).await)?;
    }

    Ok(Redirect::back())
}

/// Turns a file OpenCash does not keep into an error on the upload's field.
///
/// # Errors
///
/// Returns the validation error, or the other error unchanged.
pub fn kept(result: laravel::Result<Document>) -> laravel::Result<Document> {
    match result {
        Err(error) if error.is::<DocumentError>() => invalid!(files => "documentUnreadable"),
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
    let lines = JournalLine::query()
        .filter(JournalLine::vereniging_id.eq(vereniging) & JournalLine::journal_entry_id.is_in(&ids))
        .order_by(JournalLine::id)
        .get()
        .await?;
    let mut found = HashMap::with_capacity(entries.len());
    for entry in entries {
        let boekjaar = boekjaren
            .all
            .iter()
            .find(|boekjaar| boekjaar.id == entry.boekjaar_id)
            .or_abort(500)?;
        let number = boekjaar.entry_number(entry.number);
        let description = entry.decrypt_description().await?;
        found.insert(
            entry.id,
            Linked {
                entry,
                number,
                description,
                cents: 0,
                kostenplaatsen: Vec::new(),
            },
        );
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

/// The kostenplaatsen for the filter, by number.
fn kostenplaatsen(names: &HashMap<KostenplaatsId, String>) -> Vec<Value> {
    let mut list: Vec<(&KostenplaatsId, &String)> = names.iter().collect();
    list.sort_by(|a, b| a.1.cmp(b.1));
    list.into_iter()
        .map(|(id, label)| json!({ "value": id.to_string(), "label": label }))
        .collect()
}
