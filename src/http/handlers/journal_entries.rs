// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Boekingen: the entries of a boekjaar and the form that posts a new one (docs/ARCHITECTURE.md 4.12).

use std::collections::HashMap;

use laravel::auth::{Authenticated, Authorizable};
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use rmcp::schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::encryption;
use crate::http::handlers::documents;
use crate::http::table::{self, Dir, Facet, TableQuery};
use crate::models::Locale;
use crate::models::{
    Account, AccountId, Asset, Boekjaar, BoekjaarId, Boekjaren, Booking, BookingKind, BtwStatus, BudgetWarning,
    BudgetWarnings, Categories, Concept, ConceptId, Document, DocumentId, JournalEntry, JournalEntryId, JournalLine,
    Kostenplaats, KostenplaatsId, LedgerPolicy, McpGrant, Purchase, RecurringBooking, RecurringBookingId, Redaction,
    Relatie, Subkostenplaats, SubkostenplaatsId, User, Vereniging, VerenigingId, relatie, today,
};
use crate::rules::{BtwTarief, BtwTariefKind};
use opencash_money::Cents;

/// Picks the boekjaar the list shows, without one the boekjaar that holds today, its sort and its
/// facets: the kostenplaatsen its lines name, the kind of booking and whether it is a correction.
#[laravel::query]
pub struct ListQuery {
    boekjaar: Option<BoekjaarId>,
    #[default]
    sort: Sort,
    #[default]
    kostenplaats: Vec<KostenplaatsId>,
    #[default]
    soort: Vec<BookingKind>,
    #[default]
    correctie: Vec<Correctie>,
}

/// The columns the boekingen sort on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum Sort {
    #[default]
    Nummer,
    Datum,
    Omschrijving,
    Kostenplaats,
    Bedrag,
}

/// Whether an entry reverses or corrects another one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum Correctie {
    Ja,
    Nee,
}

/// Names the concept the form goes on with, or the document still to link it books.
#[laravel::query]
pub struct CreateQuery {
    concept: Option<ConceptId>,
    document: Option<DocumentId>,
    /// A recurring booking whose due booking the form books.
    recurring: Option<RecurringBookingId>,
    /// An entry the form starts as a copy of, dated as a new booking.
    copy: Option<JournalEntryId>,
}

/// What the booking form starts from; each is `null` when it does not.
#[derive(Default)]
pub struct Start {
    /// An own concept to go on with.
    pub concept: Value,
    /// An entry to correct.
    pub correction: Value,
    /// A document still to link.
    pub document: Value,
    /// A recurring booking whose due booking to book.
    pub recurring: Value,
    /// The form of an entry to copy.
    pub copy: Value,
}

/// One entry of the list of a boekjaar; `description` is what people wrote.
#[derive(Serialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    pub id: JournalEntryId,
    pub number: String,
    #[schemars(with = "String", extend("format" = "date"))]
    pub date: Date,
    pub description: String,
    /// The label of the kostenplaats its lines name, if they name one.
    pub kostenplaats: Option<String>,
    /// The total of its debit lines.
    #[schemars(with = "i64")]
    pub cents: Cents,
    /// Whether it reverses or corrects another entry.
    pub correction: bool,
}

/// Lists the entries of a boekjaar as a data table: searched on description and number, narrowed
/// by kostenplaats, kind and correction, sorted on a column, the newest first by default.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(table): Query<TableQuery>,
    Query(list): Query<ListQuery>,
) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let boekjaren = Boekjaren::of(vereniging, list.boekjaar).await?;
    let current = boekjaren.shown();
    let labels = Kostenplaats::labels(vereniging).await?;
    let wanted = table.search().map(str::to_lowercase);
    // The facet's value for an entry whose lines name no kostenplaats; no kostenplaats has id 0.
    let zonder = KostenplaatsId::from(0);
    let mut kostenplaats = {
        let mut options: Vec<KostenplaatsId> = labels.keys().copied().collect();
        options.sort_by_key(|id| &labels[id]);
        options.push(zonder);
        Facet::new(list.kostenplaats, options)
    };
    let mut soort = Facet::of(list.soort);
    let mut correctie = Facet::of(list.correctie);
    let mut rows = Vec::new();
    for row in entries(current, &labels).await? {
        if wanted.as_deref().is_some_and(|wanted| !row.holds(wanted)) {
            continue;
        }
        let correction = [if row.listed.correction {
            Correctie::Ja
        } else {
            Correctie::Nee
        }];
        let places = if row.kostenplaatsen.is_empty() {
            vec![zonder]
        } else {
            row.kostenplaatsen.clone()
        };
        let keeps = [
            kostenplaats.keeps(&places),
            soort.keeps(&[row.kind]),
            correctie.keeps(&correction),
        ];
        if table::others(&keeps, 0) {
            kostenplaats.count(&places);
        }
        if table::others(&keeps, 1) {
            soort.count(&[row.kind]);
        }
        if table::others(&keeps, 2) {
            correctie.count(&correction);
        }
        if keeps.iter().all(|keeps| *keeps) {
            rows.push(row.listed);
        }
    }
    let sorted = table.sorted(list.sort, Dir::Desc);
    match sorted.column {
        // The rows come the highest number first.
        Sort::Nummer if sorted.dir == Dir::Asc => rows.reverse(),
        Sort::Nummer => {}
        Sort::Datum => sorted.sort_by(&mut rows, |row| row.date),
        Sort::Omschrijving => sorted.sort_by(&mut rows, |row| row.description.to_lowercase()),
        Sort::Kostenplaats => sorted.sort_by(&mut rows, |row| row.kostenplaats.clone()),
        Sort::Bedrag => sorted.sort_by(&mut rows, |row| row.cents),
    }
    let mut facets = serde_json::Map::new();
    facets.insert("kostenplaats".into(), kostenplaats.json());
    facets.insert("soort".into(), soort.json());
    facets.insert("correctie".into(), correctie.json());
    let (rows, state) = table.page(rows, &sorted, facets)?;

    Ok(inertia::render(
        "Boekingen/Index",
        props! {
            canBook => user.can(LedgerPolicy::book, ()).await?,
            // The beginbalans belongs to the first boekjaar only; later ones carry the saldi over.
            beginbalans => current.follows.is_none(),
            kostenplaatsen => labels,
            rows,
            table => state,
        },
    ))
}

/// An entry of the list with what its facets read.
pub struct Row {
    pub listed: Listed,
    /// Every kostenplaats its lines name.
    kostenplaatsen: Vec<KostenplaatsId>,
    kind: BookingKind,
}

impl Row {
    /// Whether the description or the number holds `wanted`, which is lowercase.
    pub fn holds(&self, wanted: &str) -> bool {
        self.listed.description.to_lowercase().contains(wanted) || self.listed.number.contains(wanted)
    }
}

#[derive(db::FromRow)]
struct EntryRow {
    id: JournalEntryId,
    number: i64,
    booked_on: Date,
    description: Vec<u8>,
    correction: bool,
    opening: bool,
    first_kostenplaats: Option<KostenplaatsId>,
    #[db(json)]
    kostenplaatsen: Vec<KostenplaatsId>,
    cents: Cents,
    money_in: i64,
    money_out: i64,
}

/// Reads every entry of `boekjaar`, the highest number first, with its description decrypted.
///
/// # Errors
///
/// Returns the database's error, and a [`KeyError`](crate::encryption::KeyError) when a
/// description does not decrypt.
// NOTE: owner decision of 2026-12-16 on #124: search decrypts and filters the descriptions within
// the selected boekjaar; a blind index serves exact matches only (docs/ARCHITECTURE.md 4.1).
// RGS 3.9: BLimKas and BLimBan are the kas and bank accounts; money that reaches one and leaves
// another is an Overboeking, as the booking form makes it.
pub async fn entries(boekjaar: &Boekjaar, labels: &HashMap<KostenplaatsId, String>) -> laravel::Result<Vec<Row>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    let found = db::query!(
        "SELECT e.id, e.number, e.booked_on, e.description, e.opening,
                (e.reverses IS NOT NULL OR e.corrects IS NOT NULL) AS correction,
                (array_agg(l.kostenplaats_id ORDER BY l.id) FILTER (WHERE l.kostenplaats_id IS NOT NULL))[1]
                    AS first_kostenplaats,
                coalesce(jsonb_agg(DISTINCT l.kostenplaats_id) FILTER (WHERE l.kostenplaats_id IS NOT NULL), '[]')
                    AS kostenplaatsen,
                coalesce(sum(l.amount) FILTER (WHERE l.amount > 0), 0)::bigint AS cents,
                count(*) FILTER (WHERE l.amount > 0 AND (coalesce(s.rgs_code, a.rgs_code) LIKE 'BLimKas%'
                                                         OR coalesce(s.rgs_code, a.rgs_code) LIKE 'BLimBan%'))
                    AS money_in,
                count(*) FILTER (WHERE l.amount < 0 AND (coalesce(s.rgs_code, a.rgs_code) LIKE 'BLimKas%'
                                                         OR coalesce(s.rgs_code, a.rgs_code) LIKE 'BLimBan%'))
                    AS money_out
           FROM journal_entries e
           JOIN journal_lines l ON l.vereniging_id = e.vereniging_id AND l.journal_entry_id = e.id
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = e.vereniging_id AND s.boekjaar_id = e.boekjaar_id
                                        AND s.account_id = l.account_id
          WHERE e.vereniging_id = {vereniging} AND e.boekjaar_id = {id}
          GROUP BY e.id
          ORDER BY e.number DESC"
    )
    .select_as::<EntryRow>()
    .await?;
    let mut rows = Vec::with_capacity(found.len());
    for entry in found {
        let record = encryption::record("journal_entries", entry.id, "description");
        let kind = match (entry.money_in > 0, entry.money_out > 0) {
            _ if entry.opening => BookingKind::Memoriaal,
            (true, true) => BookingKind::Overboeking,
            (false, true) => BookingKind::Uit,
            (true, false) => BookingKind::In,
            (false, false) => BookingKind::Memoriaal,
        };
        rows.push(Row {
            listed: Listed {
                id: entry.id,
                number: boekjaar.entry_number(entry.number),
                date: entry.booked_on,
                description: encryption::decrypt_text(vereniging, &record, &entry.description).await?,
                kostenplaats: entry.first_kostenplaats.and_then(|id| labels.get(&id)).cloned(),
                cents: entry.cents,
                correction: entry.correction,
            },
            kostenplaatsen: entry.kostenplaatsen,
            kind,
        });
    }

    Ok(rows)
}

/// Shows a posted entry: who posted it and when, its lines, and its reversal and correction.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<JournalEntryId>,
    request: Request,
) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let entry = JournalEntry::query()
        .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::id.eq(id))
        .first_or_fail()
        .await?;
    let english = matches!(Locale::of(&request), Locale::En);
    let accounts: HashMap<AccountId, Account> = Account::query()
        .filter(Account::vereniging_id.eq(vereniging))
        .get()
        .await?
        .into_iter()
        .map(|account| (account.id, account))
        .collect();
    let names = Kostenplaats::labels(vereniging).await?;
    let subs = subkostenplaats_names(vereniging).await?;
    let lines = JournalLine::query()
        .filter(JournalLine::vereniging_id.eq(vereniging) & JournalLine::journal_entry_id.eq(id))
        .order_by(JournalLine::id)
        .get()
        .await?;
    let standing = entry.reverses.is_none() && entry.reversed_by().await?.is_none() && !entry.opening;
    let assets = Asset::query()
        .filter(Asset::vereniging_id.eq(vereniging))
        .filter(Asset::journal_line_id.is_in(lines.iter().map(|line| line.id).collect::<Vec<_>>()))
        .get()
        .await?;
    let description = entry.decrypt_description().await?;
    let mut total = Cents::ZERO;
    let mut shown = Vec::with_capacity(lines.len());
    for line in &lines {
        let account = accounts.get(&line.account_id).or_abort(500)?;
        if line.amount > Cents::ZERO {
            total = total.checked_add(line.amount)?;
        }
        let (name, name_en) = account.names().await?;
        let asset = if standing && line.amount > Cents::ZERO && Asset::on_asset_account(&account.rgs_code) {
            let (plichtig, btw) = Asset::btw_of_line(vereniging, line.id).await?;
            Some(json!({
                "id": assets.iter().find(|asset| asset.journal_line_id == line.id).map(|asset| asset.id),
                "date": entry.booked_on,
                "cost": line.amount,
                "kostenplaats": line.kostenplaats_id.map(|id| id.to_string()),
                "name": description,
                "plichtig": plichtig,
                "btw": btw,
            }))
        } else {
            None
        };
        shown.push(json!({
            "id": line.id,
            "account": account.id,
            "number": account.number,
            "name": if english { name_en } else { name },
            "kostenplaats": line.kostenplaats_id.and_then(|id| names.get(&id)),
            "subkostenplaats": line.subkostenplaats_id.and_then(|id| subs.get(&id)),
            "debit": line.amount.max(Cents::ZERO),
            "credit": line.amount.min(Cents::ZERO).negated(),
            "asset": asset,
        }));
    }
    let boekjaren: HashMap<BoekjaarId, Boekjaar> = Boekjaar::query()
        .filter(Boekjaar::vereniging_id.eq(vereniging))
        .get()
        .await?
        .into_iter()
        .map(|boekjaar| (boekjaar.id, boekjaar))
        .collect();
    // An entry a deleted boekjaar kept is in the archive and the export, on no page of its own.
    laravel::abort_if(
        boekjaren.get(&entry.boekjaar_id).or_abort(500)?.erased_on.is_some(),
        404,
    )?;
    let link = |other: &JournalEntry| -> laravel::Result<Value> {
        let boekjaar = boekjaren.get(&other.boekjaar_id).or_abort(500)?;
        Ok(json!({ "id": other.id, "number": boekjaar.entry_number(other.number) }))
    };
    let linked = async |id: Option<JournalEntryId>| -> laravel::Result<Value> {
        match id {
            Some(id) => link(
                &JournalEntry::query()
                    .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::id.eq(id))
                    .first_or_fail()
                    .await?,
            ),
            None => Ok(Value::Null),
        }
    };
    let reversed_by = entry.reversed_by().await?;
    let corrected_by = entry.corrected_by().await?;
    let poster = User::query()
        .filter(User::vereniging_id.eq(vereniging) & User::id.eq(entry.posted_by))
        .first_or_fail()
        .await?;
    let can_book = user.can(LedgerPolicy::book, ()).await?;
    let answered = entry.reverses.is_some() || reversed_by.is_some() || corrected_by.is_some();
    let mut documents = Vec::new();
    for document in Document::of_entry(&entry).await? {
        let mut shown = document.shown().await?;
        shown["filePages"] = json!(document.file_pages);
        shown["counterparty"] = json!(document.counterparty.is_some());
        documents.push(shown);
    }
    let mut unlinked = Vec::new();
    if can_book {
        let inbox = Document::query()
            .filter(Document::vereniging_id.eq(vereniging) & Document::journal_entry_id.is_null())
            .order_by(Document::id.desc())
            .get()
            .await?;
        for document in inbox {
            unlinked.push(json!({ "value": document.id.to_string(), "label": document.decrypt_name().await? }));
        }
    }

    Ok(inertia::render(
        "Boekingen/Show",
        props! {
            canCorrect => can_book && !answered,
            canCopy => can_book && !entry.opening,
            kostenplaatsen => if can_book { kostenplaatsen(vereniging).await? } else { Vec::new() },
            assetLife => Asset::settings(vereniging).await?.afschrijvingstermijn,
            canAddDocument => can_book && (!entry.opening || user.can(LedgerPolicy::configure, ()).await?),
            canRedact => user.can(LedgerPolicy::configure, ()).await?,
            redacted => Redaction::of_entry(&entry)
                .await?
                .into_iter()
                .map(|redaction| json!({
                    "part": redaction.part,
                    "document": redaction.document_id,
                    "page": redaction.page,
                }))
                .collect::<Vec<_>>(),
            documents,
            unlinked,
            entry => json!({
                "id": entry.id,
                "number": boekjaren.get(&entry.boekjaar_id).or_abort(500)?.entry_number(entry.number),
                "boekjaar": entry.boekjaar_id,
                "date": entry.booked_on,
                "description": description,
                "postedBy": poster.person().await?.name,
                "automatic": entry.automatic,
                "via": match entry.mcp_grant_id {
                    Some(grant) => Some(
                        McpGrant::query()
                            .filter(McpGrant::vereniging_id.eq(vereniging) & McpGrant::id.eq(grant))
                            .first_or_fail()
                            .await?
                            .decrypt_client_name()
                            .await?,
                    ),
                    None => None,
                },
                "postedAt": entry.posted_at,
                "reason": entry.decrypt_reason().await?,
                "reverses": linked(entry.reverses).await?,
                "corrects": linked(entry.corrects).await?,
                "reversedBy": reversed_by.as_ref().map(link).transpose()?,
                "correctedBy": corrected_by.as_ref().map(link).transpose()?,
                "lines": shown,
                "total": total,
            }),
        },
    ))
}

/// Shows the form for a new booking: Geld uit, Geld in, Overboeking or Memoriaal.
pub async fn create(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<CreateQuery>,
    request: Request,
) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::book, ()).await?;
    let concept = match query.concept {
        Some(id) => {
            let concept = Concept::of(&user, id).await?;
            json!({ "id": concept.id, "form": concept.draft().await? })
        }
        None => Value::Null,
    };
    let document = match query.document {
        Some(id) => {
            let document = Document::of(&user, id).await?;
            (document.journal_entry_id.is_none()).then_some(()).or_abort(404)?;
            let mut shown = document.shown().await?;
            shown["date"] = json!(document.dated_on);
            shown["cents"] = json!(document.cents);
            if let Some(invoice) = document.invoice().await? {
                shown["purchase"] = json!(Purchase::of(user.vereniging_id, &invoice).await?);
            }
            shown
        }
        None => Value::Null,
    };
    let recurring = match query.recurring {
        Some(id) => {
            let template = RecurringBooking::of(&user, id).await?;
            template.running().then_some(()).or_abort(404)?;
            json!({ "id": template.id, "form": template.draft().await? })
        }
        None => Value::Null,
    };
    let copy = match query.copy {
        Some(id) => {
            let entry = JournalEntry::query()
                .filter(JournalEntry::vereniging_id.eq(user.vereniging_id) & JournalEntry::id.eq(id))
                .first_or_fail()
                .await?;
            let boekjaar = Boekjaren::of(user.vereniging_id, None).await?.into_shown();
            json!(entry.draft(proposed_date(&boekjaar)?).await?)
        }
        None => Value::Null,
    };

    form(
        &user,
        &request,
        Start {
            concept,
            document,
            recurring,
            copy,
            ..Start::default()
        },
    )
    .await
}

/// Renders the booking form, going on with a concept, booking a document still to link or a due
/// recurring booking, copying an entry, or correcting one.
///
/// # Errors
///
/// Returns the database's error, or a key error when a name does not decrypt.
pub async fn form(user: &User, request: &Request, start: Start) -> laravel::Result<Page> {
    let vereniging = user.vereniging_id;
    let english = matches!(Locale::of(request), Locale::En);
    let names = Kostenplaats::labels(vereniging).await?;
    let mut accounts = Vec::new();
    let mut money = Vec::new();
    let boekjaar = Boekjaren::of(vereniging, None).await?.into_shown();
    let date = proposed_date(&boekjaar)?;
    let percent = |kind| BtwTarief::on(kind, date).map(|tarief| tarief.percent);
    for account in Account::bookable(vereniging, date).await? {
        let name = if english { account.name_en } else { account.name };
        if account.money {
            money.push(json!({ "value": account.id, "number": account.number, "name": name }));
        }
        accounts.push(json!({
            "value": account.id,
            "number": account.number,
            "name": name,
            "kind": account.kind,
            "kostenplaats": account.kostenplaats_id.and_then(|id| names.get(&id)),
            "openItems": relatie::holds_open_items(&account.rgs_code),
            "asset": Asset::on_asset_account(&account.rgs_code),
            "small": Asset::on_small_purchases(&account.rgs_code),
        }));
    }
    Ok(inertia::render(
        "Boekingen/Create",
        props! {
            accounts,
            moneyAccounts => money,
            kostenplaatsen => kostenplaatsen(vereniging).await?,
            subkostenplaatsen => subkostenplaatsen(vereniging).await?,
            btw => BtwStatus::plichtig_on(vereniging, date).await?,
            tarieven => json!({ "hoog": percent(BtwTariefKind::Hoog), "laag": percent(BtwTariefKind::Laag) }),
            budgets => budgets(&boekjaar).await?,
            relaties => relaties(vereniging).await?,
            lastRelaties => relatie::last_relaties(vereniging).await?,
            date,
            concept => start.concept,
            correction => start.correction,
            document => start.document,
            recurring => start.recurring,
            copy => start.copy,
            // Only the penningmeester saves a booking as a recurring one (RecurringBooking::make).
            canRepeat => user.can(LedgerPolicy::configure, ()).await?,
            assetSettings => Asset::settings(vereniging).await?,
        },
    ))
}

/// Returns the date a new booking proposes: today, or the nearest day of the boekjaar the user
/// chose when today lies outside it. The server still refuses a date outside an open boekjaar.
///
/// # Errors
///
/// Returns an error when the time zone database lacks Europe/Amsterdam.
fn proposed_date(boekjaar: &Boekjaar) -> laravel::Result<Date> {
    Ok(today()?.clamp(boekjaar.starts_on, boekjaar.ends_on))
}

/// What a booking may still add to the lasten of each kostenplaats of `boekjaar` before it reaches
/// the warning threshold (`near`) and before it goes over budget (`over`), so a form can note it; a
/// kostenplaats over budget or without begrote lasten is left out.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn budgets(boekjaar: &Boekjaar) -> laravel::Result<Value> {
    let warnings = BudgetWarnings::of(boekjaar).await?;
    let rooms: serde_json::Map<String, Value> = warnings
        .lasten
        .iter()
        .filter_map(|(id, &(begroot, booked))| {
            let (near, over) = BudgetWarning::room(begroot.get(), booked.get(), warnings.percent)?;
            Some((id.to_string(), json!({ "near": near, "over": over })))
        })
        .collect();

    Ok(Value::Object(rooms))
}

/// Posts the booking as one balanced, immutable entry.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(booking): Valid<Booking>,
) -> laravel::Result<Redirect> {
    post(&user, booking, None, "POST /boekingen").await?;

    Ok(redirect!(index))
}

/// Posts `booking` as `user`: with the concept it posts, the recurring booking it books and the
/// document it gets, as the booking form does, and with the reason it was `overridden` past a
/// reminder. `source` names the request it came from.
///
/// # Errors
///
/// Returns a `403` when `user` may not book, a `404` for a concept, recurring booking or document
/// of another vereniging, and the errors of [`JournalEntry::post`].
pub async fn post(
    user: &User,
    mut booking: Booking,
    overridden: Option<String>,
    source: &str,
) -> laravel::Result<JournalEntry> {
    user.authorize(LedgerPolicy::book, ()).await?;
    let concept = match booking.concept {
        Some(id) => Some(Concept::of(user, id).await?),
        None => None,
    };
    let mut recurring = match booking.recurring {
        Some(id) => {
            let template = RecurringBooking::of(user, id).await?;
            template.running().then_some(()).or_abort(404)?;
            Some(template)
        }
        None => None,
    };
    let (document, file) = (booking.document.take(), booking.files.take());
    let entry = booking
        .entry(user.vereniging_id, Categories::OfKind)
        .await?
        .overriding(overridden);
    let read = match &file {
        Some(file) => {
            Document::count_uploads(user, 1).await?;
            Some(documents::kept(Document::read(file).await)?)
        }
        None => None,
    };
    // The seller of an e-invoice becomes a relatie only with the entry that books it.
    let posted = db::transaction(async |_| {
        let entry = match document {
            Some(document) => Purchase::name_seller(user, document, entry).await?,
            None => entry,
        };
        let posted = JournalEntry::post(user, source, entry).await?;
        if let Some(document) = document {
            documents::linked_meanwhile(Document::link(user, document, posted.id).await)?;
        }
        Ok(posted)
    })
    .await?;
    if let Some(read) = read {
        Document::keep(user.vereniging_id, user.id, Some(user.id), None, &read, Some(posted.id)).await?;
    }
    if let Some(concept) = concept {
        concept.remove().await?;
    }
    if let Some(template) = &mut recurring {
        template.advance().await?;
    }

    Ok(posted)
}

/// Names every subkostenplaats of the vereniging as a line shows it: "210.01 Gala".
pub(crate) async fn subkostenplaats_names(
    vereniging: VerenigingId,
) -> laravel::Result<HashMap<SubkostenplaatsId, String>> {
    let places: HashMap<KostenplaatsId, Kostenplaats> = Kostenplaats::query()
        .filter(Kostenplaats::vereniging_id.eq(vereniging))
        .get()
        .await?
        .into_iter()
        .map(|place| (place.id, place))
        .collect();
    let subs = Subkostenplaats::query()
        .filter(Subkostenplaats::vereniging_id.eq(vereniging))
        .get()
        .await?;
    let mut names = HashMap::with_capacity(subs.len());
    for sub in subs {
        let place = places.get(&sub.kostenplaats_id).or_abort(500)?;
        names.insert(sub.id, format!("{} {}", sub.code(place), sub.decrypt_name().await?));
    }

    Ok(names)
}

/// Lists the relaties of the vereniging by name for a picker.
///
/// # Errors
///
/// Returns the database's error, or a key error when a name does not decrypt.
pub async fn relaties(vereniging: VerenigingId) -> laravel::Result<Vec<Value>> {
    let mut relaties: Vec<Value> = Relatie::names(vereniging)
        .await?
        .into_iter()
        .map(|(id, name)| json!({ "value": id.to_string(), "number": "", "name": name }))
        .collect();
    relaties.sort_by_cached_key(|relatie| relatie["name"].as_str().map(str::to_lowercase));

    Ok(relaties)
}

/// Lists the active kostenplaatsen by number, for the selects.
///
/// # Errors
///
/// Returns the database's error, or a key error when a name does not decrypt.
pub async fn kostenplaatsen(vereniging: VerenigingId) -> laravel::Result<Vec<Value>> {
    let places = Kostenplaats::query()
        .filter(Kostenplaats::vereniging_id.eq(vereniging) & Kostenplaats::active.eq(true))
        .order_by(Kostenplaats::number)
        .get()
        .await?;
    let mut list = Vec::with_capacity(places.len());
    for place in places {
        list.push(json!({
            "value": place.id.to_string(),
            "number": format!("{:03}", place.number),
            "name": place.decrypt_name().await?,
        }));
    }

    Ok(list)
}

/// Lists the active subkostenplaatsen per kostenplaats, or null while the layer is off.
///
/// # Errors
///
/// Returns the database's error, or a key error when a name does not decrypt.
pub async fn subkostenplaatsen(vereniging: VerenigingId) -> laravel::Result<Value> {
    if !Vereniging::subkostenplaatsen(vereniging).await? {
        return Ok(Value::Null);
    }
    let places: HashMap<KostenplaatsId, Kostenplaats> = Kostenplaats::query()
        .filter(Kostenplaats::vereniging_id.eq(vereniging))
        .get()
        .await?
        .into_iter()
        .map(|place| (place.id, place))
        .collect();
    let subs = Subkostenplaats::query()
        .filter(Subkostenplaats::vereniging_id.eq(vereniging) & Subkostenplaats::active.eq(true))
        .order_by(Subkostenplaats::number)
        .get()
        .await?;
    let mut map = serde_json::Map::new();
    for sub in subs {
        let place = places.get(&sub.kostenplaats_id).or_abort(500)?;
        let item = json!({ "value": sub.id.to_string(), "number": sub.code(place), "name": sub.decrypt_name().await? });
        if let Value::Array(list) = map
            .entry(sub.kostenplaats_id.to_string())
            .or_insert_with(|| Value::Array(Vec::new()))
        {
            list.push(item);
        }
    }

    Ok(Value::Object(map))
}
