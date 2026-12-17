// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::collections::HashMap;

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::report;
use crate::models::{
    Begroting, Boekjaren, Concept, JournalEntry, JournalEntryId, Kostenplaats, LedgerPolicy, RoleKind, RolePolicy,
    User, Vereniging,
};

/// How many of the last entries the overview lists.
const LATEST: i64 = 5;

/// Shows the overview of the signed-in user. Whoever reads the books gets the figures of the
/// boekjaar that holds today, the commissies, the last entries and, when they book, their work
/// waiting; a member without a role gets none of the books.
#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let ledger = if user.can(LedgerPolicy::view, ()).await? {
        Some(ledger(&user).await?)
    } else {
        None
    };

    Ok(inertia::render("Home", props! { shell => shell(&user).await?, ledger }))
}

/// The figures, the commissies, the last entries and the work waiting, all computed here.
async fn ledger(user: &User) -> laravel::Result<Value> {
    let vereniging = user.vereniging_id;
    let boekjaren = Boekjaren::of(vereniging, None).await?;
    let boekjaar = boekjaren.shown();
    let result = report::result(boekjaar).await?;
    let can_book = user.can(LedgerPolicy::book, ()).await?;
    let mut todo = Vec::new();
    if can_book {
        let concepten = Concept::count_of(user).await?;
        if concepten > 0 {
            todo.push(json!({ "href": "/boekingen/concepten", "kind": "concepten", "count": concepten }));
        }
    }

    let saldi: HashMap<_, _> = report::kostenplaats_saldi(boekjaar)
        .await?
        .into_iter()
        .map(|saldo| (saldo.kostenplaats_id, saldo))
        .collect();
    let places = Kostenplaats::query()
        .filter(Kostenplaats::vereniging_id.eq(vereniging) & Kostenplaats::is_commissie.eq(true))
        .order_by(Kostenplaats::number)
        .get()
        .await?;
    let mut commissies = Vec::with_capacity(places.len());
    for place in places {
        let saldo = saldi.get(&place.id);
        if !place.active && saldo.is_none() {
            continue;
        }
        commissies.push(json!({
            "id": place.id,
            "number": format!("{:03}", place.number),
            "name": place.decrypt_name().await?,
            "href": format!("/rapporten/kostenplaatsen/{}?boekjaar={}", place.id, boekjaar.id),
            "baten": saldo.map_or(0, |saldo| saldo.baten),
            "lasten": saldo.map_or(0, |saldo| saldo.lasten),
            "saldo": saldo.map_or(0, |saldo| saldo.saldo),
        }));
    }

    let latest = report::latest_entries(boekjaar, LATEST).await?;
    let ids: Vec<JournalEntryId> = latest.iter().map(|entry| entry.journal_entry_id).collect();
    let found = JournalEntry::query()
        .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::id.is_in(&ids))
        .get()
        .await?;
    let mut descriptions = HashMap::with_capacity(found.len());
    for entry in &found {
        descriptions.insert(entry.id, entry.decrypt_description().await?);
    }
    let names = Kostenplaats::labels(vereniging).await?;
    let entries = latest
        .iter()
        .map(|entry| {
            Ok(json!({
                "id": entry.journal_entry_id,
                "number": boekjaar.entry_number(entry.number),
                "date": entry.booked_on,
                "description": descriptions.get(&entry.journal_entry_id).or_abort(500)?,
                "kostenplaats": entry.kostenplaats_id.and_then(|id| names.get(&id)),
                "cents": entry.cents,
            }))
        })
        .collect::<laravel::Result<Vec<_>>>()?;

    // The lasten booked against the begrote lasten of the latest version, Onvoorzien included.
    let budget = match Begroting::versions(boekjaar).await?.last() {
        Some(version) => {
            let total = version
                .lines()
                .await?
                .values()
                .try_fold(version.onvoorzien, |sum, line| sum.checked_add(line.lasten))
                .or_abort(500)?;
            // NOTE: no specification governs this: our own design; the share rounds down to a whole
            // percent, so the bar never shows a budget as used before it is.
            let percent = if total > 0 {
                result.lasten.max(0).checked_mul(100).or_abort(500)? / total
            } else {
                0
            };
            Some(json!({ "booked": result.lasten, "total": total, "percent": percent }))
        }
        None => None,
    };

    Ok(json!({
        "boekjaar": boekjaar.label(),
        "canBook": can_book,
        "figures": {
            "money": report::money(boekjaar).await?,
            "result": result.saldo,
            "lasten": result.lasten,
            "budget": budget,
        },
        "todo": todo,
        "commissies": commissies,
        "entries": entries,
    }))
}

/// Describes the frame of the app for `user`: the vereniging, the user and the pages they may open.
///
/// # Errors
///
/// Returns the database's error, or a key error when the person fields do not decrypt.
pub async fn shell(user: &User) -> laravel::Result<Value> {
    let vereniging = Vereniging::find_or_fail(user.vereniging_id).await?;
    let person = user.person().await?;
    let mut items = vec![json!({ "href": "/home", "page": "overzicht" })];
    if user.can(LedgerPolicy::view, ()).await? {
        let mut boekingen = json!({ "href": "/boekingen", "page": "boekingen" });
        // Concepten are the own drafts of whoever books.
        if user.can(LedgerPolicy::book, ()).await? {
            let count = Concept::count_of(user).await?;
            boekingen["children"] = json!([{ "href": "/boekingen/concepten", "page": "concepten", "count": count }]);
        }
        items.push(boekingen);
        items.push(json!({ "page": "rapporten", "children": [
            { "href": "/rapporten/grootboek", "page": "grootboek" },
            { "href": "/rapporten/saldibalans", "page": "saldibalans" },
            { "href": "/rapporten/staat-van-baten-en-lasten", "page": "resultaat" },
            { "href": "/rapporten/kostenplaatsen", "page": "kostenplaatsRapport" },
        ] }));
    }
    let mut navigation = vec![json!({ "items": items })];
    let settings = if user.can(RolePolicy::view, ()).await? {
        Some("/settings/users")
    } else if user.can(LedgerPolicy::view, ()).await? {
        Some("/settings/kostenplaatsen")
    } else {
        None
    };
    if let Some(href) = settings {
        navigation.push(json!({ "end": true, "items": [{ "href": href, "page": "instellingen" }] }));
    }
    let read_only = match user.role().await?.map(|role| role.kind) {
        Some(RoleKind::Kascommissie) => Some("kascommissie"),
        Some(RoleKind::AspirantPenningmeester) => Some("aspirant"),
        _ => None,
    };

    Ok(json!({
        "vereniging": vereniging.name,
        "user": { "name": person.name, "email": person.email },
        "account": "/account/passkeys",
        "banner": null,
        "readOnly": read_only,
        "navigation": navigation,
    }))
}
