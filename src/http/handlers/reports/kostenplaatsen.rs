// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The kostenplaatsen of the boekjaar: baten, lasten and saldo per kostenplaats, and per
//! subkostenplaats on the page of one kostenplaats (docs/ARCHITECTURE.md 4.5).

use std::collections::{BTreeMap, HashMap};

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use opencash_money::Cents;
use serde_json::{Value, json};

use super::account_name;
use super::export::{Cell, Format, Section, Table};
use crate::models::Locale;
use crate::models::report::{self, Descriptions, Lines};
use crate::models::{
    Begroting, BegrotingId, Boekjaar, BoekjaarId, BudgetWarning, BudgetWarnings, Kostenplaats, KostenplaatsId,
    LedgerPolicy, Subkostenplaats, SubkostenplaatsId, User, Vereniging, booked_reserves,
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
            cells.extend([Cell::Cents(Cents::new(baten)?), Cell::Cents(Cents::new(lasten)?)]);
        }
        cells.extend([
            Cell::Cents(Cents::new(self.baten)?),
            Cell::Cents(Cents::new(self.lasten)?),
        ]);
        cells.push(match self.verschil()? {
            Some(verschil) => Cell::Cents(Cents::new(verschil)?),
            None => Cell::Cents(Cents::new(self.baten.checked_sub(self.lasten).or_abort(500)?)?),
        });
        Ok(cells)
    }
}

/// The begroting and realisatie of every kostenplaats in a boekjaar, in the versions shown.
struct Overview {
    versions: Vec<Begroting>,
    /// The places in `versions` of the versions shown.
    shown: Vec<usize>,
    compare: bool,
    rows: Vec<(Kostenplaats, String, Row)>,
    onvoorzien: Row,
    total: Row,
    groups: BTreeMap<i16, String>,
    reserveringen: Vec<Reservering>,
}

/// The planned toevoeging or onttrekking of one reserve in each version shown, and what the
/// resultaatbestemming booked.
struct Reservering {
    toevoeging: bool,
    /// The Dutch and the English name of the reserve.
    reserve: (String, String),
    budgets: Vec<i64>,
    booked: i64,
}

impl Reservering {
    /// Lists the reserveringen of `boekjaar` in the versions `shown`; a reserve and kind without
    /// any amount stays out.
    ///
    /// # Errors
    ///
    /// Returns the database's error, and a key error when a name does not decrypt.
    // NOTE: docs/ARCHITECTURE.md 4.5: the reserveringen stand as their own block under the baten
    // and lasten, from the resultaatbestemming; which accounts and how booked splits: decision on
    // #859.
    async fn of(boekjaar: &Boekjaar, shown: impl Iterator<Item = &Begroting>) -> laravel::Result<Vec<Self>> {
        let mut planned = Vec::new();
        for version in shown {
            planned.push(version.reserve_lines().await?);
        }
        let booked = booked_reserves(boekjaar).await?;
        let mut listed = Vec::new();
        for account in Begroting::reserves(boekjaar.vereniging_id).await? {
            let (added, withdrawn) = booked.get(&account.id).copied().unwrap_or_default();
            for (toevoeging, booked) in [(true, added), (false, withdrawn)] {
                let budgets: Vec<i64> = planned
                    .iter()
                    .map(|lines| {
                        lines
                            .get(&account.id)
                            .map_or(0, |line| if toevoeging { line.toevoeging } else { line.onttrekking })
                    })
                    .collect();
                if booked == 0 && budgets.iter().all(|&cents| cents == 0) {
                    continue;
                }
                listed.push(Self {
                    toevoeging,
                    reserve: (account.name.clone(), account.name_en.clone()),
                    budgets,
                    booked,
                });
            }
        }

        Ok(listed)
    }

    fn name(&self, locale: Locale) -> &str {
        account_name(locale, &self.reserve.0, &self.reserve.1)
    }

    fn props(&self, keys: &[String], locale: Locale) -> Value {
        let budgets: serde_json::Map<String, Value> = keys
            .iter()
            .cloned()
            .zip(self.budgets.iter().copied().map(Value::from))
            .collect();
        json!({
            "kind": if self.toevoeging { "toevoeging" } else { "onttrekking" },
            "reserve": self.name(locale),
            "budgets": budgets,
            "booked": self.booked,
        })
    }
}

impl Overview {
    /// Gathers the figures of `boekjaar` in the version `versie` asks for: an id, `vergelijken`
    /// for every version side by side, or without one the latest.
    ///
    /// # Errors
    ///
    /// Returns a `404` for a version the boekjaar does not have, and the database's error.
    async fn of(boekjaar: &Boekjaar, versie: Option<&str>) -> laravel::Result<Self> {
        let vereniging = boekjaar.vereniging_id;
        let saldi: HashMap<KostenplaatsId, report::KostenplaatsSaldo> = report::kostenplaats_saldi(boekjaar)
            .await?
            .into_iter()
            .map(|saldo| (saldo.kostenplaats_id, saldo))
            .collect();
        let versions = Begroting::versions(boekjaar).await?;
        let compare = versie == Some(COMPARE) && versions.len() > 1;
        let shown: Vec<usize> = match versie {
            _ if compare => (0..versions.len()).collect(),
            None | Some(COMPARE) => versions.len().checked_sub(1).into_iter().collect(),
            Some(asked) => {
                let id = asked.parse::<BegrotingId>().ok().or_abort(404)?;
                vec![versions.iter().position(|version| version.id == id).or_abort(404)?]
            }
        };
        let mut lines = Vec::with_capacity(shown.len());
        for &place in &shown {
            lines.push(versions[place].lines().await?);
        }
        let places = Kostenplaats::query()
            .filter(Kostenplaats::vereniging_id.eq(vereniging))
            .order_by(Kostenplaats::number)
            .get()
            .await?;
        let mut rows = Vec::with_capacity(places.len());
        for place in places {
            let saldo = saldi.get(&place.id);
            let budgets = lines
                .iter()
                .map(|lines| lines.get(&place.id).map_or((0, 0), |line| (line.baten, line.lasten)))
                .collect();
            let name = place.decrypt_name().await?;
            let row = Row {
                budgets,
                baten: saldo.map_or(0, |saldo| saldo.baten),
                lasten: saldo.map_or(0, |saldo| saldo.lasten),
            };
            rows.push((place, name, row));
        }
        let onvoorzien = Row {
            budgets: shown.iter().map(|&place| (0, versions[place].onvoorzien)).collect(),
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

        Ok(Self {
            compare,
            rows,
            onvoorzien,
            reserveringen: Reservering::of(boekjaar, shown.iter().map(|&place| &versions[place])).await?,
            total,
            groups: Kostenplaatsgroep::names(vereniging).await?,
            versions,
            shown,
        })
    }

    fn shown(&self) -> impl Iterator<Item = &Begroting> {
        self.shown.iter().map(|&place| &self.versions[place])
    }

    /// The range of a hundred a kostenplaats number falls in, with its name; none when no range is
    /// named.
    // NOTE: docs/ARCHITECTURE.md 4.5 (owner, 2026-12-16): a named range of a hundred is a heading;
    // without any names the list stands on number alone.
    fn heading(&self, number: i32) -> Option<(i32, Option<&String>)> {
        if self.groups.is_empty() {
            return None;
        }
        let start = number / 100 * 100;
        Some((
            start,
            i16::try_from(start).ok().and_then(|start| self.groups.get(&start)),
        ))
    }

    /// Writes the overview as a table to export.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](crate::encryption::KeyError) when a version name does not decrypt,
    /// and a `500` when the strings lack a key.
    async fn table(&self, boekjaar: &Boekjaar, locale: Locale) -> laravel::Result<Table> {
        let mut table = Table::new(locale, "kostenplaatsen", boekjaar.label())?;
        let (baten, lasten) = (table.text("baten")?, table.text("lasten")?);
        table.columns.push(table.text("kostenplaats")?);
        for version in self.shown() {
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
            .push(table.text(if self.shown.is_empty() { "saldo" } else { "verschil" })?);
        let width = table.columns.len();
        table.rows.push(self.total.cells(table.text("total")?)?);
        let mut current = None;
        for (place, name, row) in &self.rows {
            let group = self.heading(place.number);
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
        if !self.shown.is_empty() {
            table.rows.push(self.onvoorzien.cells(table.text("onvoorzien")?)?);
        }
        if !self.reserveringen.is_empty() {
            let (toevoeging, onttrekking) = (table.text("toevoeging")?, table.text("onttrekking")?);
            let mut columns = vec![table.text("description")?];
            for version in self.shown() {
                columns.push(version.decrypt_name().await?);
            }
            columns.push(realisatie);
            let rows = self
                .reserveringen
                .iter()
                .map(|reservering| -> laravel::Result<Vec<Cell>> {
                    let kind = if reservering.toevoeging {
                        &toevoeging
                    } else {
                        &onttrekking
                    };
                    let mut cells = vec![Cell::Text(format!("{kind} {}", reservering.name(locale)))];
                    for &cents in &reservering.budgets {
                        cells.push(Cell::Cents(Cents::new(cents)?));
                    }
                    cells.push(Cell::Cents(Cents::new(reservering.booked)?));
                    Ok(cells)
                })
                .collect::<laravel::Result<_>>()?;
            table.sections.push(Section {
                title: table.text("reserveringen")?,
                columns,
                rows,
            });
        }

        Ok(table)
    }
}

/// Writes the kostenplaatsen of `boekjaar` against the latest version of its begroting as a table
/// to export.
///
/// # Errors
///
/// Returns a [`KeyError`](crate::encryption::KeyError) when a name does not decrypt, the
/// database's error and a `500` when the strings lack a key.
pub(crate) async fn table(boekjaar: &Boekjaar, locale: Locale) -> laravel::Result<Table> {
    Overview::of(boekjaar, None).await?.table(boekjaar, locale).await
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
    let overview = Overview::of(boekjaar, query.versie.as_deref()).await?;
    if let Some(format) = query.formaat {
        let table = overview.table(boekjaar, Locale::of(&request)).await?;
        return Ok(table.download(format)?.into_response());
    }
    let mut names = Vec::with_capacity(overview.versions.len());
    for version in &overview.versions {
        names.push(json!({ "key": version.id.to_string(), "name": version.decrypt_name().await?, "adoptedOn": version.adopted_on }));
    }
    let keys: Vec<String> = overview.shown().map(|version| version.id.to_string()).collect();
    let percent = Vereniging::budget_warning_percent(vereniging).await?;
    let mut listed = Vec::with_capacity(overview.rows.len());
    for (place, name, row) in &overview.rows {
        let mut props = row.props(&keys, Some(percent))?;
        props["group"] = json!(overview.heading(place.number).map(|(start, name)| label(start, name)));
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
    let onvoorzien = if overview.shown.is_empty() {
        None
    } else {
        Some(overview.onvoorzien.props(&keys, None)?)
    };
    let total = overview.total.props(&keys, None)?;
    let locale = Locale::of(&request);
    let reserveringen: Vec<Value> = overview
        .reserveringen
        .iter()
        .map(|reservering| reservering.props(&keys, locale))
        .collect();

    Ok(inertia::render(
        "Rapporten/Kostenplaatsen",
        props! {
            boekjaren => boekjaren.props(),
            versions => names,
            version => if overview.compare { Some(COMPARE.to_owned()) } else { keys.first().cloned() },
            shown => keys,
            kostenplaatsen => listed,
            onvoorzien,
            total,
            reserveringen,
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
                Cell::Cents(Cents::new(found.map_or(0, |row| row.baten))?),
                Cell::Cents(Cents::new(found.map_or(0, |row| row.lasten))?),
                Cell::Cents(Cents::new(found.map_or(0, |row| row.saldo))?),
            ]);
        }
        let sum = vec![
            Cell::Text(table.text("total")?),
            Cell::Cents(Cents::new(totals.as_ref().map_or(0, |totals| totals.baten))?),
            Cell::Cents(Cents::new(totals.as_ref().map_or(0, |totals| totals.lasten))?),
            Cell::Cents(Cents::new(totals.as_ref().map_or(0, |totals| totals.saldo))?),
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
    let descriptions = Descriptions::of(vereniging, rows.iter().map(|line| &line.source)).await?;
    let locale = Locale::of(&request);
    let lines = rows
        .iter()
        .map(|line| {
            Ok(json!({
                "id": line.source.entry(),
                "number": line.source.label(Some(boekjaar)),
                "date": line.booked_on,
                "description": descriptions.get(&line.source)?,
                "account": format!("{} {}", line.account_number, account_name(locale, &line.account_name, &line.account_name_en)),
                "subkostenplaats": line.subkostenplaats_id.and_then(labelled),
                "cents": line.cents,
            }))
        })
        .collect::<laravel::Result<Vec<_>>>()?;
    Ok(inertia::render(
        "Rapporten/Kostenplaats",
        props! {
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
