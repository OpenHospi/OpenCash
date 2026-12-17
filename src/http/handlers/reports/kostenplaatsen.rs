// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The kostenplaatsen of the boekjaar: baten, lasten and saldo per kostenplaats, and per
//! subkostenplaats on the page of one kostenplaats (docs/ARCHITECTURE.md 4.5).

use std::collections::HashMap;

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{Boekjaren, account_name};
use crate::http::handlers::home;
use crate::http::handlers::language::Locale;
use crate::models::report::{self, Lines};
use crate::models::{
    BoekjaarId, JournalEntry, JournalEntryId, Kostenplaats, KostenplaatsId, LedgerPolicy, Subkostenplaats,
    SubkostenplaatsId, User,
};

/// Lists every kostenplaats, inactive ones included, with its baten, lasten and saldo.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<super::ReportQuery>,
) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let boekjaren = Boekjaren::of(vereniging, query.boekjaar).await?;
    let saldi: HashMap<KostenplaatsId, report::KostenplaatsSaldo> = report::kostenplaats_saldi(boekjaren.shown())
        .await?
        .into_iter()
        .map(|saldo| (saldo.kostenplaats_id, saldo))
        .collect();
    let places = Kostenplaats::query()
        .filter(Kostenplaats::vereniging_id.eq(vereniging))
        .order_by(Kostenplaats::number)
        .get()
        .await?;
    let mut rows = Vec::with_capacity(places.len());
    for place in &places {
        let saldo = saldi.get(&place.id);
        rows.push(json!({
            "id": place.id,
            "number": format!("{:03}", place.number),
            "name": place.decrypt_name().await?,
            "active": place.active,
            "baten": saldo.map_or(0, |saldo| saldo.baten),
            "lasten": saldo.map_or(0, |saldo| saldo.lasten),
            "saldo": saldo.map_or(0, |saldo| saldo.saldo),
        }));
    }
    let total = report::result(boekjaren.shown()).await?;

    Ok(inertia::render(
        "Rapporten/Kostenplaatsen",
        props! {
            shell => home::shell(&user).await?,
            boekjaren => boekjaren.props(),
            kostenplaatsen => rows,
            total => json!({ "baten": total.baten, "lasten": total.lasten, "saldo": total.saldo }),
        },
    ))
}

/// Picks the boekjaar and the lines the page lists: one subkostenplaats's, or `zonder` for those
/// without one.
#[laravel::query]
pub struct ShowQuery {
    boekjaar: Option<BoekjaarId>,
    subkostenplaats: Option<String>,
}

/// Shows one kostenplaats in the boekjaar: its baten, lasten and saldo, the same per
/// subkostenplaats with "Zonder subkostenplaats", and its lines.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<KostenplaatsId>,
    Query(query): Query<ShowQuery>,
    request: Request,
) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let place = Kostenplaats::query()
        .filter(Kostenplaats::vereniging_id.eq(vereniging) & Kostenplaats::id.eq(id))
        .first_or_fail()
        .await?;
    let boekjaren = Boekjaren::of(vereniging, query.boekjaar).await?;
    let boekjaar = boekjaren.shown();
    let subs = Subkostenplaats::query()
        .filter(Subkostenplaats::vereniging_id.eq(vereniging) & Subkostenplaats::kostenplaats_id.eq(id))
        .order_by(Subkostenplaats::number)
        .get()
        .await?;
    let mut sub_names = HashMap::with_capacity(subs.len());
    for sub in &subs {
        sub_names.insert(sub.id, sub.decrypt_name().await?);
    }
    let labelled = |sub: SubkostenplaatsId| {
        let found = subs.iter().find(|found| found.id == sub)?;
        Some(format!("{} {}", found.code(&place), sub_names.get(&sub)?))
    };
    let (lines, filter) = match query.subkostenplaats.as_deref() {
        None => (Lines::All, None),
        Some("zonder") => (Lines::Without, Some(json!({ "name": null }))),
        Some(asked) => {
            let sub = asked.parse::<SubkostenplaatsId>().ok().or_abort(404)?;
            (Lines::Of(sub), Some(json!({ "name": labelled(sub).or_abort(404)? })))
        }
    };
    let totals = report::kostenplaats_saldi(boekjaar)
        .await?
        .into_iter()
        .find(|saldo| saldo.kostenplaats_id == id);
    let figures = Subkostenplaats::figures(vereniging, id, boekjaar.id).await?;
    let href = |filter: &str| {
        format!(
            "/rapporten/kostenplaatsen/{id}?boekjaar={}&subkostenplaats={filter}",
            boekjaar.id
        )
    };
    let split: Option<Vec<Value>> = (!subs.is_empty()).then(|| {
        let row = |sub: Option<&Subkostenplaats>| {
            let found = figures
                .iter()
                .find(|row| row.subkostenplaats_id == sub.map(|sub| sub.id));
            json!({
                "number": sub.map(|sub| sub.code(&place)),
                "name": sub.and_then(|sub| sub_names.get(&sub.id)),
                "baten": found.map_or(0, |row| row.baten),
                "lasten": found.map_or(0, |row| row.lasten),
                "saldo": found.map_or(0, |row| row.saldo),
                "href": sub.map_or_else(|| href("zonder"), |sub| href(&sub.id.to_string())),
            })
        };
        subs.iter().map(Some).chain([None]).map(row).collect()
    });
    let rows = report::kostenplaats_lines(boekjaar, id, lines).await?;
    let entry_ids: Vec<JournalEntryId> = rows.iter().map(|line| line.journal_entry_id).collect();
    let entries = JournalEntry::query()
        .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::id.is_in(&entry_ids))
        .get()
        .await?;
    let mut descriptions = HashMap::with_capacity(entries.len());
    for entry in &entries {
        descriptions.insert(entry.id, entry.decrypt_description().await?);
    }
    let locale = Locale::of(&request);
    let lines = rows
        .iter()
        .map(|line| {
            Ok(json!({
                "id": line.journal_entry_id,
                "number": boekjaar.entry_number(line.number),
                "date": line.booked_on,
                "description": descriptions.get(&line.journal_entry_id).or_abort(500)?,
                "account": format!("{} {}", line.account_number, account_name(locale, &line.account_name, &line.account_name_en)),
                "subkostenplaats": line.subkostenplaats_id.and_then(labelled),
                "cents": line.cents,
            }))
        })
        .collect::<laravel::Result<Vec<_>>>()?;
    Ok(inertia::render(
        "Rapporten/Kostenplaats",
        props! {
            shell => home::shell(&user).await?,
            kostenplaats => json!({
                "id": place.id,
                "number": format!("{:03}", place.number),
                "name": place.decrypt_name().await?,
                "commissie": place.is_commissie,
                "active": place.active,
            }),
            boekjaren => boekjaren.props(),
            totals => json!({
                "baten": totals.as_ref().map_or(0, |totals| totals.baten),
                "lasten": totals.as_ref().map_or(0, |totals| totals.lasten),
                "saldo": totals.as_ref().map_or(0, |totals| totals.saldo),
            }),
            subkostenplaatsen => split,
            filter,
            lines,
        },
    ))
}
