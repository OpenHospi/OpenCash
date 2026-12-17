// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Boekingen: the entries of a boekjaar and the form that posts a new one (docs/ARCHITECTURE.md 4.12).

use std::collections::HashMap;

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::pagination::{self, Paginator};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::home;
use crate::http::handlers::language::Locale;
use crate::models::{
    Account, Boekjaar, BoekjaarId, Booking, Concept, ConceptId, JournalEntry, JournalEntryId, JournalLine,
    Kostenplaats, KostenplaatsId, LedgerPolicy, Subkostenplaats, User, Vereniging, VerenigingId,
};

const PER_PAGE: u64 = 25;

/// Picks the boekjaar the list shows, without one the boekjaar that holds today, and what to
/// search for in it.
#[laravel::query]
pub struct ListQuery {
    boekjaar: Option<BoekjaarId>,
    zoek: Option<String>,
}

/// Names the concept the form goes on with.
#[laravel::query]
pub struct CreateQuery {
    concept: Option<ConceptId>,
}

/// The debit total and the first kostenplaats of an entry, which the list shows.
#[derive(Default)]
struct Summary {
    cents: i64,
    kostenplaats: Option<KostenplaatsId>,
}

/// Lists the entries of a boekjaar, the newest first, a page at a time.
pub async fn index(Authenticated(user): Authenticated<User>, Query(list): Query<ListQuery>) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let boekjaren = Boekjaar::query()
        .filter(Boekjaar::vereniging_id.eq(vereniging))
        .order_by(Boekjaar::starts_on.desc())
        .get()
        .await?;
    let today = today()?;
    let current = match list.boekjaar {
        Some(id) => boekjaren.iter().find(|boekjaar| boekjaar.id == id).or_abort(404)?,
        None => boekjaren
            .iter()
            .find(|boekjaar| boekjaar.starts_on <= today && today <= boekjaar.ends_on)
            .or_else(|| boekjaren.first())
            .or_abort(404)?,
    };
    let entries = JournalEntry::query()
        .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::boekjaar_id.eq(current.id))
        .order_by(JournalEntry::number.desc());
    let search = list.zoek.as_deref().map(str::trim).filter(|search| !search.is_empty());
    let page = match search {
        None => {
            let page = entries.paginate(PER_PAGE).await?;
            let (total, current_page) = (page.total(), page.current_page());
            let mut described = Vec::with_capacity(page.items().len());
            for entry in page.into_items() {
                let description = entry.decrypt_description().await?;
                described.push((entry, description));
            }
            Paginator::new(described, total, PER_PAGE, current_page)
        }
        Some(search) => found(entries.get().await?, current, search).await?,
    };
    let ids: Vec<JournalEntryId> = page.items().iter().map(|(entry, _)| entry.id).collect();
    let lines = JournalLine::query()
        .filter(JournalLine::vereniging_id.eq(vereniging) & JournalLine::journal_entry_id.is_in(&ids))
        .order_by(JournalLine::id)
        .get()
        .await?;
    let mut summaries: HashMap<JournalEntryId, Summary> = HashMap::with_capacity(ids.len());
    for line in lines {
        let summary = summaries.entry(line.journal_entry_id).or_default();
        if line.amount > 0 {
            summary.cents = summary.cents.checked_add(line.amount).or_abort(500)?;
        }
        summary.kostenplaats = summary.kostenplaats.or(line.kostenplaats_id);
    }
    let names = kostenplaats_names(vereniging).await?;
    let mut entries = Vec::with_capacity(ids.len());
    for (entry, description) in page.items() {
        let summary = summaries.get(&entry.id).or_abort(500)?;
        entries.push(json!({
            "id": entry.id,
            "number": current.entry_number(entry.number),
            "date": entry.booked_on,
            "description": description,
            "kostenplaats": summary.kostenplaats.and_then(|id| names.get(&id)),
            "cents": summary.cents,
        }));
    }

    Ok(inertia::render(
        "Boekingen/Index",
        props! {
            shell => home::shell(&user).await?,
            canBook => user.can(LedgerPolicy::book, ()).await?,
            boekjaren => boekjaren
                .iter()
                .map(|boekjaar| json!({ "id": boekjaar.id, "label": boekjaar.label() }))
                .collect::<Vec<_>>(),
            boekjaar => current.id,
            entries,
            search,
            page => json!({ "current": page.current_page(), "last": page.last_page(), "total": page.total() }),
        },
    ))
}

/// Keeps the entries of `boekjaar` whose description or number holds `search`, ignoring case, and
/// returns the page the request asks for. The descriptions are encrypted, so the server decrypts
/// every one of the boekjaar to search them.
// NOTE: owner decision of 2026-12-16 on #124: search decrypts and filters the descriptions within
// the selected boekjaar; a blind index serves exact matches only (docs/ARCHITECTURE.md 4.1).
async fn found(
    entries: Vec<JournalEntry>,
    boekjaar: &Boekjaar,
    search: &str,
) -> laravel::Result<Paginator<(JournalEntry, String)>> {
    let wanted = search.to_lowercase();
    let mut matches = Vec::new();
    for entry in entries {
        let description = entry.decrypt_description().await?;
        if description.to_lowercase().contains(&wanted) || boekjaar.entry_number(entry.number).contains(&wanted) {
            matches.push((entry, description));
        }
    }
    let total = u64::try_from(matches.len())?;
    let page = pagination::current_page();
    let skip = usize::try_from(page.saturating_sub(1).saturating_mul(PER_PAGE))?;
    let shown = matches
        .into_iter()
        .skip(skip)
        .take(usize::try_from(PER_PAGE)?)
        .collect();

    Ok(Paginator::new(shown, total, PER_PAGE, page))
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
    let vereniging = user.vereniging_id;
    let english = matches!(Locale::of(&request), Locale::En);
    let names = kostenplaats_names(vereniging).await?;
    let mut accounts = Vec::new();
    let mut money = Vec::new();
    let today = today()?;
    for account in Account::bookable(vereniging, today).await? {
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
        }));
    }

    Ok(inertia::render(
        "Boekingen/Create",
        props! {
            shell => home::shell(&user).await?,
            accounts,
            moneyAccounts => money,
            kostenplaatsen => kostenplaatsen(vereniging).await?,
            subkostenplaatsen => subkostenplaatsen(vereniging).await?,
            today,
            concept,
        },
    ))
}

/// Posts the booking as one balanced, immutable entry.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(booking): Valid<Booking>,
) -> laravel::Result<Redirect> {
    user.authorize(LedgerPolicy::book, ()).await?;
    let concept = match booking.concept {
        Some(id) => Some(Concept::of(&user, id).await?),
        None => None,
    };
    let entry = booking.entry(user.vereniging_id).await?;
    JournalEntry::post(&user, "POST /boekingen", entry).await?;
    if let Some(concept) = concept {
        concept.remove().await?;
    }

    Ok(redirect!(index))
}

/// Returns today's date in the Netherlands.
fn today() -> laravel::Result<laravel::time::civil::Date> {
    Ok(laravel::now().in_tz("Europe/Amsterdam")?.date())
}

/// Names every kostenplaats of the vereniging as a line shows it: "210 Borrel".
async fn kostenplaats_names(vereniging: VerenigingId) -> laravel::Result<HashMap<KostenplaatsId, String>> {
    let places = Kostenplaats::query()
        .filter(Kostenplaats::vereniging_id.eq(vereniging))
        .get()
        .await?;
    let mut names = HashMap::with_capacity(places.len());
    for place in places {
        names.insert(place.id, format!("{:03} {}", place.number, place.decrypt_name().await?));
    }

    Ok(names)
}

/// Lists the active kostenplaatsen by number, for the selects.
async fn kostenplaatsen(vereniging: VerenigingId) -> laravel::Result<Vec<Value>> {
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
async fn subkostenplaatsen(vereniging: VerenigingId) -> laravel::Result<Value> {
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
