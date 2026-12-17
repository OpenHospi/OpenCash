// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The kostenplaatsen of the boekjaar: baten, lasten and saldo per kostenplaats, and per
//! subkostenplaats on the page of one kostenplaats (docs/ARCHITECTURE.md 4.5).

use std::collections::HashMap;

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::account_name;
use super::export::{Cell, Format, Table};
use crate::http::handlers::home;
use crate::http::handlers::language::Locale;
use crate::models::report::{self, Lines};
use crate::models::{
    BoekjaarId, JournalEntry, JournalEntryId, Kostenplaats, KostenplaatsId, LedgerPolicy, Subkostenplaats,
    SubkostenplaatsId, User,
};
use crate::models::{Boekjaren, Kostenplaatsgroep};

/// Lists every kostenplaats, inactive ones included, with its baten, lasten and saldo.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<super::ReportQuery>,
    request: Request,
) -> laravel::Result<Response> {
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
    let mut named = Vec::with_capacity(places.len());
    for place in &places {
        named.push((
            place,
            place.decrypt_name().await?,
            saldi
                .get(&place.id)
                .map_or((0, 0, 0), |saldo| (saldo.baten, saldo.lasten, saldo.saldo)),
        ));
    }
    let total = report::result(boekjaren.shown()).await?;
    // NOTE: docs/ARCHITECTURE.md 4.5 (owner, 2026-12-16): a named range of a hundred is a heading;
    // without any names the list stands on number alone.
    let names = Kostenplaatsgroep::names(vereniging).await?;
    let heading = |number: i32| -> Option<String> {
        if names.is_empty() {
            return None;
        }
        let start = number / 100 * 100;
        let name = i16::try_from(start).ok().and_then(|start| names.get(&start));
        Some(name.map_or_else(|| start.to_string(), |name| format!("{start} {name}")))
    };
    if let Some(format) = query.formaat {
        let mut table = Table::new(Locale::of(&request), "kostenplaatsen", boekjaren.shown().label())?.columns(&[
            "kostenplaats",
            "baten",
            "lasten",
            "saldo",
        ])?;
        let mut shown = None;
        for (place, name, (baten, lasten, saldo)) in &named {
            let group = heading(place.number);
            if let Some(text) = &group
                && group != shown
            {
                table
                    .rows
                    .push(vec![Cell::Text(text.clone()), Cell::Empty, Cell::Empty, Cell::Empty]);
                shown = group;
            }
            table.rows.push(vec![
                Cell::Text(format!("{:03} {name}", place.number)),
                Cell::Cents(*baten),
                Cell::Cents(*lasten),
                Cell::Cents(*saldo),
            ]);
        }
        let sum = vec![
            Cell::Text(table.text("total")?),
            Cell::Cents(total.baten),
            Cell::Cents(total.lasten),
            Cell::Cents(total.saldo),
        ];
        table.rows.push(sum);
        return Ok(table.download(format)?.into_response());
    }
    let rows: Vec<Value> = named
        .iter()
        .map(|(place, name, (baten, lasten, saldo))| {
            json!({
                "group": heading(place.number),
                "id": place.id,
                "number": format!("{:03}", place.number),
                "name": name,
                "active": place.active,
                "baten": baten,
                "lasten": lasten,
                "saldo": saldo,
            })
        })
        .collect();

    Ok(inertia::render(
        "Rapporten/Kostenplaatsen",
        props! {
            shell => home::shell(&user).await?,
            boekjaren => boekjaren.props(),
            kostenplaatsen => rows,
            total => json!({ "baten": total.baten, "lasten": total.lasten, "saldo": total.saldo }),
        },
    )
    .into_response())
}

/// Picks the boekjaar and the lines the page lists: one subkostenplaats's, or `zonder` for those
/// without one.
#[laravel::query]
pub struct ShowQuery {
    boekjaar: Option<BoekjaarId>,
    subkostenplaats: Option<String>,
    formaat: Option<Format>,
}

/// Shows one kostenplaats in the boekjaar: its baten, lasten and saldo, the same per
/// subkostenplaats with "Zonder subkostenplaats", and its lines.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<KostenplaatsId>,
    Query(query): Query<ShowQuery>,
    request: Request,
) -> laravel::Result<Response> {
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
    if let Some(format) = query.formaat {
        let locale = Locale::of(&request);
        let mut table = Table::new(locale, "kostenplaatsen", boekjaar.label())?.columns(&[
            "subkostenplaats",
            "baten",
            "lasten",
            "saldo",
        ])?;
        table.title = format!("{} {:03} {}", table.title, place.number, place.decrypt_name().await?);
        for sub in subs.iter().map(Some).chain([None]) {
            let found = figures
                .iter()
                .find(|row| row.subkostenplaats_id == sub.map(|sub| sub.id));
            let name = match sub {
                Some(sub) => labelled(sub.id).or_abort(500)?,
                None => table.text("without")?,
            };
            table.rows.push(vec![
                Cell::Text(name),
                Cell::Cents(found.map_or(0, |row| row.baten)),
                Cell::Cents(found.map_or(0, |row| row.lasten)),
                Cell::Cents(found.map_or(0, |row| row.saldo)),
            ]);
        }
        let sum = vec![
            Cell::Text(table.text("total")?),
            Cell::Cents(totals.as_ref().map_or(0, |totals| totals.baten)),
            Cell::Cents(totals.as_ref().map_or(0, |totals| totals.lasten)),
            Cell::Cents(totals.as_ref().map_or(0, |totals| totals.saldo)),
        ];
        table.rows.push(sum);
        return Ok(table.download(format)?.into_response());
    }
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
    )
    .into_response())
}
