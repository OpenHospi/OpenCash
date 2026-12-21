// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The kostenplaatsen of the boekjaar: baten, lasten and saldo per kostenplaats, and per
//! subkostenplaats on the page of one kostenplaats (docs/ARCHITECTURE.md 4.5).

use std::collections::{BTreeMap, HashMap};

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use opencash_money::Cents;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::account_name;
use super::export::{Cell, Format, Section, Table};
use crate::http::table::{self, Dir, Facet, TableQuery};
use crate::models::Locale;
use crate::models::report::{self, Descriptions};
use crate::models::{
    AccountId, Begroting, BegrotingId, Boekjaar, BoekjaarId, BudgetWarning, BudgetWarnings, JournalEntryId,
    Kostenplaats, KostenplaatsId, LedgerPolicy, Subkostenplaats, SubkostenplaatsId, User, Vereniging, booked_reserves,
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
type Budgets = Vec<(Cents, Cents)>;

/// One row of the report: the budgets of the versions shown and the realised baten and lasten.
struct Row {
    budgets: Budgets,
    baten: Cents,
    lasten: Cents,
}

impl Row {
    /// The realised saldo less the begrote saldo of the last version shown; `None` without one.
    fn verschil(&self) -> laravel::Result<Option<Cents>> {
        let Some(&(baten, lasten)) = self.budgets.last() else {
            return Ok(None);
        };
        Ok(Some(
            self.baten
                .checked_sub(self.lasten)?
                .checked_sub(baten.checked_sub(lasten)?)?,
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
            "saldo": self.baten.checked_sub(self.lasten)?,
            "verschil": verschil,
            "warning": percent.zip(self.budgets.last()).and_then(|(percent, &(_, begroot))| BudgetWarning::of(begroot.get(), self.lasten.get(), percent)),
        }))
    }

    fn cells(&self, label: String) -> laravel::Result<Vec<Cell>> {
        let mut cells = vec![Cell::Text(label)];
        for &(baten, lasten) in &self.budgets {
            cells.extend([Cell::Cents(baten), Cell::Cents(lasten)]);
        }
        cells.extend([Cell::Cents(self.baten), Cell::Cents(self.lasten)]);
        cells.push(Cell::Cents(match self.verschil()? {
            Some(verschil) => verschil,
            None => self.baten.checked_sub(self.lasten)?,
        }));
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
    /// The realised saldo of the boekjaar before, when the export shows it beside this one.
    previous: Option<Previous>,
}

/// The realised saldo per kostenplaats of an earlier boekjaar, and of the whole boekjaar.
struct Previous {
    label: String,
    saldi: HashMap<KostenplaatsId, Cents>,
    total: Cents,
}

impl Previous {
    /// Gathers the saldi of `boekjaar` from the same figures its own report shows.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    async fn of(boekjaar: &Boekjaar) -> laravel::Result<Self> {
        Ok(Self {
            label: boekjaar.label(),
            saldi: report::kostenplaats_saldi(boekjaar)
                .await?
                .into_iter()
                .map(|saldo| (saldo.kostenplaats_id, saldo.saldo))
                .collect(),
            total: report::result(boekjaar).await?.saldo,
        })
    }
}

/// The planned toevoeging or onttrekking of one reserve in each version shown, and what the
/// resultaatbestemming booked.
struct Reservering {
    toevoeging: bool,
    /// The Dutch and the English name of the reserve.
    reserve: (String, String),
    budgets: Vec<Cents>,
    booked: Cents,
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
                let budgets: Vec<Cents> = planned
                    .iter()
                    .map(|lines| {
                        lines.get(&account.id).map_or(Cents::ZERO, |line| {
                            if toevoeging { line.toevoeging } else { line.onttrekking }
                        })
                    })
                    .collect();
                if booked == Cents::ZERO && budgets.iter().all(|&cents| cents == Cents::ZERO) {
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
            .zip(self.budgets.iter().map(|cents| json!(cents)))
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
                .map(|lines| {
                    lines
                        .get(&place.id)
                        .map_or(Default::default(), |line| (line.baten, line.lasten))
                })
                .collect();
            let name = place.decrypt_name().await?;
            let row = Row {
                budgets,
                baten: saldo.map_or(Cents::ZERO, |saldo| saldo.baten),
                lasten: saldo.map_or(Cents::ZERO, |saldo| saldo.lasten),
            };
            rows.push((place, name, row));
        }
        let onvoorzien = Row {
            budgets: shown
                .iter()
                .map(|&place| (Cents::ZERO, versions[place].onvoorzien))
                .collect(),
            baten: Cents::ZERO,
            lasten: Cents::ZERO,
        };
        let result = report::result(boekjaar).await?;
        let mut total = Row {
            budgets: onvoorzien.budgets.clone(),
            baten: result.baten,
            lasten: result.lasten,
        };
        for (_, _, row) in &rows {
            for (sum, &(baten, lasten)) in total.budgets.iter_mut().zip(&row.budgets) {
                *sum = (sum.0.checked_add(baten)?, sum.1.checked_add(lasten)?);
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
            previous: None,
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
        if let Some(previous) = &self.previous {
            table
                .columns
                .push(format!("{} {}", table.text("saldo")?, previous.label));
        }
        let width = table.columns.len();
        let before = |cells: &mut Vec<Cell>, cents: Option<Cents>| {
            if self.previous.is_some() {
                cells.push(cents.map_or(Cell::Empty, Cell::Cents));
            }
        };
        let mut total = self.total.cells(table.text("total")?)?;
        before(&mut total, self.previous.as_ref().map(|previous| previous.total));
        table.rows.push(total);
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
            let mut cells = row.cells(format!("{:03} {name}", place.number))?;
            before(
                &mut cells,
                self.previous
                    .as_ref()
                    .map(|previous| previous.saldi.get(&place.id).copied().unwrap_or(Cents::ZERO)),
            );
            table.rows.push(cells);
        }
        if !self.shown.is_empty() {
            let mut cells = self.onvoorzien.cells(table.text("onvoorzien")?)?;
            before(&mut cells, None);
            table.rows.push(cells);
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
                    cells.extend(reservering.budgets.iter().copied().map(Cell::Cents));
                    cells.push(Cell::Cents(reservering.booked));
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

/// Writes the kostenplaatsen of `boekjaar` against `version` of its begroting for the ALV-overzicht,
/// with the realised saldo of `prior` beside each when OpenCash holds that boekjaar.
///
/// # Errors
///
/// Returns a [`KeyError`](crate::encryption::KeyError) when a name does not decrypt, the
/// database's error and a `500` when the strings lack a key.
// NOTE: BW 2:363 lid 5 asks the prior year beside each post under Titel 9; for a vereniging under
// BW 2:48 the ALV-overzicht follows it as good practice (decision on #1377).
pub(crate) async fn alv_table(
    boekjaar: &Boekjaar,
    version: Option<&Begroting>,
    prior: Option<&Boekjaar>,
    locale: Locale,
) -> laravel::Result<Table> {
    let versie = version.map(|version| version.id.to_string());
    let mut overview = Overview::of(boekjaar, versie.as_deref()).await?;
    if let Some(prior) = prior {
        overview.previous = Some(Previous::of(prior).await?);
    }
    overview.table(boekjaar, locale).await
}

/// Writes `version` of the begroting of `boekjaar` as a table: the begrote baten, lasten and saldo
/// of every kostenplaats it budgets, Onvoorzien and the total.
///
/// # Errors
///
/// Returns a [`KeyError`](crate::encryption::KeyError) when a name does not decrypt, the
/// database's error and a `500` when the strings lack a key.
pub(crate) async fn begroting_table(
    boekjaar: &Boekjaar,
    version: &Begroting,
    locale: Locale,
) -> laravel::Result<Table> {
    let overview = Overview::of(boekjaar, Some(&version.id.to_string())).await?;
    let mut table =
        Table::new(locale, "begroting", boekjaar.label())?.columns(&["kostenplaats", "baten", "lasten", "saldo"])?;
    let cells = |label: String, budgets: &Budgets| -> laravel::Result<Vec<Cell>> {
        let (baten, lasten) = budgets.first().copied().unwrap_or_default();
        Ok(vec![
            Cell::Text(label),
            Cell::Cents(baten),
            Cell::Cents(lasten),
            Cell::Cents(baten.checked_sub(lasten)?),
        ])
    };
    for (place, name, row) in &overview.rows {
        if row.budgets.iter().all(|&budget| budget == (Cents::ZERO, Cents::ZERO)) {
            continue;
        }
        table
            .rows
            .push(cells(format!("{:03} {name}", place.number), &row.budgets)?);
    }
    table
        .rows
        .push(cells(table.text("onvoorzien")?, &overview.onvoorzien.budgets)?);
    table.rows.push(cells(table.text("total")?, &overview.total.budgets)?);

    Ok(table)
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

/// Picks the boekjaar, the file to export to, and how the lines sort and narrow: the facets
/// subkostenplaats (0 for none) and rekening.
#[laravel::query]
pub struct ShowQuery {
    pub boekjaar: Option<BoekjaarId>,
    pub formaat: Option<Format>,
    #[default]
    pub sort: LineSort,
    #[default]
    pub subkostenplaats: Vec<SubkostenplaatsId>,
    #[default]
    pub rekening: Vec<AccountId>,
}

/// The columns the lines of a kostenplaats sort on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum LineSort {
    #[default]
    Datum,
    Omschrijving,
    Rekening,
    Bedrag,
}

/// A line of the kostenplaats page; baten positive.
#[derive(Serialize)]
struct LineRow {
    id: Option<JournalEntryId>,
    number: String,
    date: Date,
    description: String,
    account: String,
    subkostenplaats: Option<String>,
    cents: Cents,
}

/// Shows one kostenplaats in the boekjaar: its baten, lasten and saldo, the same per
/// subkostenplaats with "Zonder subkostenplaats", and its lines as a data table.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<KostenplaatsId>,
    Query(table): Query<TableQuery>,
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
    let totals = report::kostenplaats_saldi(boekjaar)
        .await?
        .into_iter()
        .find(|saldo| saldo.kostenplaats_id == id);
    let figures = Subkostenplaats::figures(vereniging, id, boekjaar.id).await?;
    // The begrote saldo in the current version of the begroting, what is left of it, and its warning.
    let budget = match Begroting::current(boekjaar).await? {
        Some(version) => {
            let line = version.lines().await?.get(&id).copied();
            let begroot = line.map_or(Ok(Cents::ZERO), |line| line.baten.checked_sub(line.lasten))?;
            let saldo = totals.as_ref().map_or(Cents::ZERO, |totals| totals.saldo);
            let warning = BudgetWarnings::of(boekjaar).await?.of_kostenplaats(id);
            Some(json!({ "saldo": begroot, "left": saldo.checked_sub(begroot)?, "warning": warning }))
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
                Cell::Cents(found.map_or(Cents::ZERO, |row| row.baten)),
                Cell::Cents(found.map_or(Cents::ZERO, |row| row.lasten)),
                Cell::Cents(found.map_or(Cents::ZERO, |row| row.saldo)),
            ]);
        }
        let sum = vec![
            Cell::Text(table.text("total")?),
            Cell::Cents(totals.as_ref().map_or(Cents::ZERO, |totals| totals.baten)),
            Cell::Cents(totals.as_ref().map_or(Cents::ZERO, |totals| totals.lasten)),
            Cell::Cents(totals.as_ref().map_or(Cents::ZERO, |totals| totals.saldo)),
        ];
        table.rows.push(sum);
        return Ok(table.download(format)?.into_response());
    }
    // The facet's value for the lines without a subkostenplaats; no subkostenplaats has id 0.
    let zonder = SubkostenplaatsId::from(0);
    let href = |sub: SubkostenplaatsId| {
        format!(
            "/rapporten/kostenplaatsen/{id}?boekjaar={}&subkostenplaats[]={sub}",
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
                "baten": found.map_or(Cents::ZERO, |row| row.baten),
                "lasten": found.map_or(Cents::ZERO, |row| row.lasten),
                "saldo": found.map_or(Cents::ZERO, |row| row.saldo),
                "href": href(sub.map_or(zonder, |sub| sub.id)),
            })
        };
        subs.iter().map(Some).chain([None]).map(row).collect()
    });
    let lines = report::kostenplaats_lines(boekjaar, id).await?;
    let descriptions = Descriptions::of(vereniging, lines.iter().map(|line| &line.source)).await?;
    let locale = Locale::of(&request);
    let mut accounts: Vec<(AccountId, String)> = Vec::new();
    for line in &lines {
        if !accounts.iter().any(|(id, _)| *id == line.account_id) {
            let label = format!(
                "{} {}",
                line.account_number,
                account_name(locale, &line.account_name, &line.account_name_en)
            );
            accounts.push((line.account_id, label));
        }
    }
    accounts.sort_by(|a, b| a.1.cmp(&b.1));
    let mut rekening = Facet::new(query.rekening, accounts.iter().map(|(id, _)| *id).collect());
    let mut options: Vec<SubkostenplaatsId> = subs.iter().map(|sub| sub.id).collect();
    options.push(zonder);
    let mut subkostenplaats = Facet::new(query.subkostenplaats, options);
    let wanted = table.search().map(str::to_lowercase);
    let mut rows = Vec::new();
    for line in &lines {
        let description = descriptions.get(&line.source)?;
        let number = line.source.label(Some(boekjaar));
        if wanted
            .as_deref()
            .is_some_and(|wanted| !description.to_lowercase().contains(wanted) && !number.contains(wanted))
        {
            continue;
        }
        let sub = [line.subkostenplaats_id.unwrap_or(zonder)];
        let account = [line.account_id];
        let keeps = [subkostenplaats.keeps(&sub), rekening.keeps(&account)];
        if table::others(&keeps, 0) {
            subkostenplaats.count(&sub);
        }
        if table::others(&keeps, 1) {
            rekening.count(&account);
        }
        if keeps.iter().all(|keeps| *keeps) {
            rows.push(LineRow {
                id: line.source.entry(),
                number,
                date: line.booked_on,
                description: description.to_owned(),
                account: accounts
                    .iter()
                    .find(|(id, _)| *id == line.account_id)
                    .map(|(_, label)| label.clone())
                    .unwrap_or_default(),
                subkostenplaats: line.subkostenplaats_id.and_then(labelled),
                cents: line.cents,
            });
        }
    }
    let sorted = table.sorted(query.sort, Dir::Desc);
    match sorted.column {
        // The lines come newest first.
        LineSort::Datum => {
            if sorted.dir == Dir::Asc {
                rows.reverse();
            }
        }
        LineSort::Omschrijving => sorted.sort_by(&mut rows, |row| table::natural(&row.description)),
        LineSort::Rekening => sorted.sort_by(&mut rows, |row| table::natural(&row.account)),
        LineSort::Bedrag => sorted.sort_by(&mut rows, |row| row.cents),
    }
    let mut facets = serde_json::Map::from_iter([("rekening".to_owned(), rekening.json())]);
    if !subs.is_empty() {
        facets.insert("subkostenplaats".to_owned(), subkostenplaats.json());
    }
    let (rows, state) = table.page(rows, &sorted, facets)?;
    let accounts: Vec<Value> = accounts
        .into_iter()
        .map(|(id, label)| json!({ "value": id.to_string(), "label": label }))
        .collect();
    let subkostenplaatsen: Vec<Value> = subs
        .iter()
        .filter_map(|sub| Some(json!({ "value": sub.id.to_string(), "label": labelled(sub.id)? })))
        .collect();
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
            totals => json!({
                "baten": totals.as_ref().map_or(Cents::ZERO, |totals| totals.baten),
                "lasten": totals.as_ref().map_or(Cents::ZERO, |totals| totals.lasten),
                "saldo": totals.as_ref().map_or(Cents::ZERO, |totals| totals.saldo),
            }),
            budget,
            split,
            subkostenplaatsen,
            accounts,
            rows,
            table => state,
        },
    )
    .into_response())
}
