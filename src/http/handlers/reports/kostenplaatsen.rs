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
    Begroting, BegrotingId, BoekjaarId, BudgetWarning, BudgetWarnings, JournalEntry, JournalEntryId, Kostenplaats,
    KostenplaatsId, LedgerPolicy, Subkostenplaats, SubkostenplaatsId, User, Vereniging,
};
use crate::models::{Boekjaren, Kostenplaatsgroep};

/// Picks the boekjaar, the version of the begroting (an id, or `vergelijken` for every version
/// side by side; without one the latest) and the file to export to.
#[laravel::query]
pub struct IndexQuery {
    boekjaar: Option<BoekjaarId>,
    versie: Option<String>,
    formaat: Option<Format>,
}

/// The begrote baten and lasten of one row in each version shown, in cents.
type Budgets = Vec<(i64, i64)>;

/// One row of the report: the budgets of the versions shown and the realised baten and lasten.
struct Row {
    budgets: Budgets,
    baten: i64,
    lasten: i64,
}

impl Row {
    /// The realised saldo less the begrote saldo of the last version shown; `None` without one.
    fn verschil(&self) -> laravel::Result<Option<i64>> {
        let Some(&(baten, lasten)) = self.budgets.last() else {
            return Ok(None);
        };
        let saldo = |baten: i64, lasten: i64| baten.checked_sub(lasten).or_abort(500);
        Ok(Some(
            saldo(self.baten, self.lasten)?
                .checked_sub(saldo(baten, lasten)?)
                .or_abort(500)?,
        ))
    }

    /// The figures of the row, with the warning on its lasten against the last version shown at the
    /// threshold `percent`, or none for a row that is no kostenplaats.
    fn props(&self, keys: &[String], percent: Option<i16>) -> laravel::Result<Value> {
        let budgets: serde_json::Map<String, Value> = keys
            .iter()
            .zip(&self.budgets)
            .map(|(key, (baten, lasten))| (key.clone(), json!({ "baten": baten, "lasten": lasten })))
            .collect();
        let verschil = self.verschil()?;
        Ok(json!({
            "budgets": budgets,
            "baten": self.baten,
            "lasten": self.lasten,
            "saldo": self.baten.checked_sub(self.lasten).or_abort(500)?,
            "verschil": verschil,
            "warning": percent.zip(self.budgets.last()).and_then(|(percent, &(_, begroot))| BudgetWarning::of(begroot, self.lasten, percent)),
        }))
    }

    fn cells(&self, label: String) -> laravel::Result<Vec<Cell>> {
        let mut cells = vec![Cell::Text(label)];
        for &(baten, lasten) in &self.budgets {
            cells.extend([Cell::Cents(baten), Cell::Cents(lasten)]);
        }
        cells.extend([Cell::Cents(self.baten), Cell::Cents(self.lasten)]);
        cells.push(match self.verschil()? {
            Some(verschil) => Cell::Cents(verschil),
            None => Cell::Cents(self.baten.checked_sub(self.lasten).or_abort(500)?),
        });
        Ok(cells)
    }
}

/// Lists every kostenplaats, inactive ones included, with its begrote and realised baten and
/// lasten and the difference, under the named ranges of a hundred, with Onvoorzien and the total.
// NOTE: docs/ARCHITECTURE.md 4.5 (owner, 2026-12-15 and 2026-12-16): begroting and realisatie side
// by side per kostenplaats for baten, lasten and saldo, with the difference; OpenCash writes no text.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<IndexQuery>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let boekjaren = Boekjaren::of(vereniging, query.boekjaar).await?;
    let boekjaar = boekjaren.shown();
    let saldi: HashMap<KostenplaatsId, report::KostenplaatsSaldo> = report::kostenplaats_saldi(boekjaar)
        .await?
        .into_iter()
        .map(|saldo| (saldo.kostenplaats_id, saldo))
        .collect();
    let versions = Begroting::versions(boekjaar).await?;
    let compare = query.versie.as_deref() == Some(COMPARE) && versions.len() > 1;
    let shown: Vec<&Begroting> = match query.versie.as_deref() {
        _ if compare => versions.iter().collect(),
        None | Some(COMPARE) => versions.last().into_iter().collect(),
        Some(asked) => {
            let id = asked.parse::<BegrotingId>().ok().or_abort(404)?;
            vec![versions.iter().find(|version| version.id == id).or_abort(404)?]
        }
    };
    let mut lines = Vec::with_capacity(shown.len());
    let mut names = Vec::with_capacity(versions.len());
    for version in &shown {
        lines.push(version.lines().await?);
    }
    for version in &versions {
        names.push(json!({ "key": version.id.to_string(), "name": version.decrypt_name().await?, "adoptedOn": version.adopted_on }));
    }
    let keys: Vec<String> = shown.iter().map(|version| version.id.to_string()).collect();
    let places = Kostenplaats::query()
        .filter(Kostenplaats::vereniging_id.eq(vereniging))
        .order_by(Kostenplaats::number)
        .get()
        .await?;
    let mut rows = Vec::with_capacity(places.len());
    for place in &places {
        let saldo = saldi.get(&place.id);
        let budgets = lines
            .iter()
            .map(|lines| lines.get(&place.id).map_or((0, 0), |line| (line.baten, line.lasten)))
            .collect();
        rows.push((
            place,
            place.decrypt_name().await?,
            Row {
                budgets,
                baten: saldo.map_or(0, |saldo| saldo.baten),
                lasten: saldo.map_or(0, |saldo| saldo.lasten),
            },
        ));
    }
    let onvoorzien = Row {
        budgets: shown.iter().map(|version| (0, version.onvoorzien)).collect(),
        baten: 0,
        lasten: 0,
    };
    let result = report::result(boekjaar).await?;
    let mut total = Row {
        budgets: onvoorzien.budgets.clone(),
        baten: result.baten,
        lasten: result.lasten,
    };
    for (_, _, row) in &rows {
        for (sum, &(baten, lasten)) in total.budgets.iter_mut().zip(&row.budgets) {
            *sum = (
                sum.0.checked_add(baten).or_abort(500)?,
                sum.1.checked_add(lasten).or_abort(500)?,
            );
        }
    }
    // NOTE: docs/ARCHITECTURE.md 4.5 (owner, 2026-12-16): a named range of a hundred is a heading;
    // without any names the list stands on number alone.
    let groups = Kostenplaatsgroep::names(vereniging).await?;
    let heading = |number: i32| -> Option<(i32, Option<&String>)> {
        if groups.is_empty() {
            return None;
        }
        let start = number / 100 * 100;
        Some((start, i16::try_from(start).ok().and_then(|start| groups.get(&start))))
    };
    if let Some(format) = query.formaat {
        let mut table = Table::new(Locale::of(&request), "kostenplaatsen", boekjaar.label())?;
        let (baten, lasten) = (table.text("baten")?, table.text("lasten")?);
        table.columns.push(table.text("kostenplaats")?);
        for version in &shown {
            let name = version.decrypt_name().await?;
            table
                .columns
                .extend([format!("{name} {baten}"), format!("{name} {lasten}")]);
        }
        let realisatie = table.text("realisatie")?;
        table
            .columns
            .extend([format!("{realisatie} {baten}"), format!("{realisatie} {lasten}")]);
        table
            .columns
            .push(table.text(if shown.is_empty() { "saldo" } else { "verschil" })?);
        let width = table.columns.len();
        table.rows.push(total.cells(table.text("total")?)?);
        let mut current = None;
        for (place, name, row) in &rows {
            let group = heading(place.number);
            if let Some((start, name)) = group
                && group != current
            {
                table.rows.push(
                    std::iter::once(Cell::Text(label(start, name)))
                        .chain(std::iter::repeat_with(|| Cell::Empty).take(width - 1))
                        .collect(),
                );
                current = group;
            }
            table.rows.push(row.cells(format!("{:03} {name}", place.number))?);
        }
        if !shown.is_empty() {
            table.rows.push(onvoorzien.cells(table.text("onvoorzien")?)?);
        }
        return Ok(table.download(format)?.into_response());
    }
    let percent = Vereniging::budget_warning_percent(vereniging).await?;
    let mut listed = Vec::with_capacity(rows.len());
    for (place, name, row) in &rows {
        let mut props = row.props(&keys, Some(percent))?;
        props["group"] = json!(heading(place.number).map(|(start, name)| label(start, name)));
        props["number"] = json!(format!("{:03}", place.number));
        props["kostenplaats"] = json!(name);
        props["active"] = json!(place.active);
        props["href"] = json!(format!(
            "/rapporten/kostenplaatsen/{}?boekjaar={}",
            place.id, boekjaar.id
        ));
        props["subkostenplaatsen"] = Value::Null;
        listed.push(props);
    }
    let onvoorzien = if shown.is_empty() {
        None
    } else {
        Some(onvoorzien.props(&keys, None)?)
    };
    let total = total.props(&keys, None)?;

    Ok(inertia::render(
        "Rapporten/Kostenplaatsen",
        props! {
            shell => home::shell(&user).await?,
            boekjaren => boekjaren.props(),
            versions => names,
            version => if compare { Some(COMPARE.to_owned()) } else { keys.first().cloned() },
            shown => keys,
            kostenplaatsen => listed,
            onvoorzien,
            total,
        },
    )
    .into_response())
}

/// Names a range of a hundred as its heading: "200 Commissies", or "200" without a name.
fn label(start: i32, name: Option<&String>) -> String {
    name.map_or_else(|| start.to_string(), |name| format!("{start} {name}"))
}

/// The `versie` that shows every version of the begroting side by side.
const COMPARE: &str = "vergelijken";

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
    // The begrote saldo in the current version of the begroting, what is left of it, and its warning.
    let budget = match Begroting::current(boekjaar).await? {
        Some(version) => {
            let line = version.lines().await?.get(&id).copied();
            let begroot = line
                .map_or(Some(0), |line| line.baten.checked_sub(line.lasten))
                .or_abort(500)?;
            let saldo = totals.as_ref().map_or(0, |totals| totals.saldo);
            let warning = BudgetWarnings::of(boekjaar).await?.of_kostenplaats(id);
            Some(json!({ "saldo": begroot, "left": saldo.checked_sub(begroot).or_abort(500)?, "warning": warning }))
        }
        None => None,
    };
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
            budget,
            subkostenplaatsen => split,
            filter,
            lines,
        },
    )
    .into_response())
}
