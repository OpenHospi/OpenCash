// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Grootboek: the saldo of every account, and per account its lines in the boekjaar.

use std::collections::HashMap;

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use opencash_money::Cents;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::export::{Cell, Format, Table};
use super::{ReportQuery, account_name, previous_saldi};
use crate::http::handlers::journal_entries::Correctie;
use crate::http::table::{self, Dir, Facet, TableQuery};
use crate::models::Locale;
use crate::models::report::{self, Descriptions, Nature};
use crate::models::{Account, AccountId, AccountKind, LedgerPolicy, User};
use crate::models::{Boekjaar, BoekjaarId, Boekjaren, JournalEntryId, Kostenplaats, KostenplaatsId};

/// The order of the groups: the balans, then the staat van baten en lasten.
const KINDS: [AccountKind; 5] = [
    AccountKind::Bezitting,
    AccountKind::EigenVermogen,
    AccountKind::Schuld,
    AccountKind::Baten,
    AccountKind::Lasten,
];

/// Lists every account with lines by kind, each with its eindsaldo on its own side.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<ReportQuery>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let boekjaren = Boekjaren::of(user.vereniging_id, query.boekjaar).await?;
    let locale = Locale::of(&request);
    if let Some(format) = query.formaat {
        return Ok(table(boekjaren.shown(), locale)
            .await?
            .download(format)?
            .into_response());
    }
    let saldi = report::saldi(boekjaren.shown(), boekjaren.shown()).await?;
    let (prior, previous) = previous_saldi(&boekjaren).await?;
    let side = |kind: AccountKind, cents: Cents| if kind.debit_side() { cents } else { cents.negated() };
    let groups: Vec<_> = KINDS
        .iter()
        .map(|&kind| {
            let lines: Vec<_> = saldi
                .iter()
                .filter(|saldo| saldo.kind() == kind)
                .map(|saldo| {
                    json!({
                        "id": saldo.account_id,
                        "number": saldo.number,
                        "name": account_name(locale, &saldo.name, &saldo.name_en),
                        "cents": side(kind, saldo.cents),
                        "previous": previous.get(&saldo.account_id).map(|&cents| side(kind, cents)),
                    })
                })
                .collect();
            json!({ "kind": kind, "lines": lines })
        })
        .filter(|group| group["lines"].as_array().is_some_and(|lines| !lines.is_empty()))
        .collect();

    Ok(inertia::render("Rapporten/Grootboek", props! { groups, prior }).into_response())
}

/// Picks the boekjaar, the file to export to, and the lines an account page shows: the facets
/// kostenplaats (0 for none) and correctie, and a date range within the boekjaar.
#[laravel::query]
pub struct AccountQuery {
    pub boekjaar: Option<BoekjaarId>,
    pub formaat: Option<Format>,
    #[default]
    pub sort: LineSort,
    #[default]
    pub kostenplaats: Vec<KostenplaatsId>,
    #[default]
    pub correctie: Vec<Correctie>,
    pub van: Option<Date>,
    pub tot: Option<Date>,
}

/// An account's lines sort on their date only, since each carries the saldo after it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum LineSort {
    #[default]
    Datum,
}

/// A line of the account page, with the saldo after it over the lines the filters keep.
#[derive(Serialize)]
struct Row {
    id: Option<JournalEntryId>,
    number: String,
    date: Date,
    description: String,
    kostenplaats: Option<String>,
    debit: Cents,
    credit: Cents,
    saldo: Cents,
    corrected: bool,
    #[serde(skip)]
    amount: Cents,
    /// Its place among the kept lines, by date.
    #[serde(skip)]
    at: usize,
}

/// Shows one account in the boekjaar as a data table: the lines the filters keep, each with the
/// saldo after them, and per page the saldo before its first line and after its last, debit
/// positive. A search hides lines without changing a saldo.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<AccountId>,
    Query(table): Query<TableQuery>,
    Query(query): Query<AccountQuery>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let account = Account::query()
        .filter(Account::vereniging_id.eq(vereniging) & Account::id.eq(id))
        .first_or_fail()
        .await?;
    let (name, name_en) = account.names().await?;
    let boekjaren = Boekjaren::of(vereniging, query.boekjaar).await?;
    let boekjaar = boekjaren.shown();
    let kind = Nature::of(boekjaar, id).await?.kind();
    let names = Kostenplaats::labels(vereniging).await?;
    let from = query.van.map_or(boekjaar.starts_on, |van| van.max(boekjaar.starts_on));
    let to = query.tot.map_or(boekjaar.ends_on, |tot| tot.min(boekjaar.ends_on));
    let lines = if from <= to {
        report::account_lines(boekjaar, id, from, to).await?
    } else {
        Vec::new()
    };
    let descriptions = Descriptions::of(vereniging, lines.iter().map(|line| &line.source)).await?;
    // The facet's value for a line without a kostenplaats; no kostenplaats has id 0.
    let zonder = KostenplaatsId::from(0);
    let mut options: Vec<KostenplaatsId> = names.keys().copied().collect();
    options.sort_by_key(|id| &names[id]);
    options.push(zonder);
    let mut kostenplaats = Facet::new(query.kostenplaats, options);
    let mut correctie = Facet::of(query.correctie);
    let corrected = |corrected: bool| if corrected { Correctie::Ja } else { Correctie::Nee };
    let begin = report::opening(boekjaar, id, from.min(to))
        .await?
        .of(|place, was| kostenplaats.keeps(&[place.unwrap_or(zonder)]) && correctie.keeps(&[corrected(was)]))?;
    let wanted = table.search().map(str::to_lowercase);
    let mut saldo = begin;
    let mut kept = 0;
    let mut rows = Vec::new();
    for line in &lines {
        let place = [line.kostenplaats_id.unwrap_or(zonder)];
        let state = [corrected(line.corrected)];
        let keeps = [kostenplaats.keeps(&place), correctie.keeps(&state)];
        if table::others(&keeps, 0) {
            kostenplaats.count(&place);
        }
        if table::others(&keeps, 1) {
            correctie.count(&state);
        }
        if !keeps.iter().all(|keeps| *keeps) {
            continue;
        }
        saldo = saldo.checked_add(line.amount)?;
        kept += 1;
        let description = descriptions.get(&line.source)?;
        let number = line.source.label(Some(boekjaar));
        if wanted
            .as_deref()
            .is_some_and(|wanted| !description.to_lowercase().contains(wanted) && !number.contains(wanted))
        {
            continue;
        }
        rows.push(Row {
            id: line.source.entry(),
            number,
            date: line.booked_on,
            description: description.to_owned(),
            kostenplaats: line.kostenplaats_id.and_then(|id| names.get(&id)).cloned(),
            debit: line.amount.max(Cents::ZERO),
            credit: line.amount.negated().max(Cents::ZERO),
            saldo,
            corrected: line.corrected,
            amount: line.amount,
            at: kept - 1,
        });
    }
    let end = saldo;
    let locale = Locale::of(&request);
    if let Some(format) = query.formaat {
        let title = format!("{} {}", account.number, account_name(locale, &name, &name_en));
        return Ok(export(locale, &title, boekjaar, [(from, begin), (to, end)], &rows)?
            .download(format)?
            .into_response());
    }
    let sorted = table.sorted(query.sort, Dir::Asc);
    if sorted.dir == Dir::Desc {
        rows.reverse();
    }
    let facets = serde_json::Map::from_iter([
        ("kostenplaats".to_owned(), kostenplaats.json()),
        ("correctie".to_owned(), correctie.json()),
    ]);
    let (rows, state) = table.page(rows, &sorted, facets)?;
    let earliest = rows.iter().min_by_key(|row| row.at);
    let latest = rows.iter().max_by_key(|row| row.at);
    let opens = earliest.is_none_or(|row| row.at == 0);
    let closes = latest.is_none_or(|row| row.at + 1 == kept);
    let page_begin = match earliest {
        Some(row) => row.saldo.checked_sub(row.amount)?,
        None => begin,
    };

    Ok(inertia::render(
        "Rapporten/Rekening",
        props! {
            account => json!({
                "id": account.id,
                "number": account.number,
                "name": account_name(locale, &name, &name_en),
                "kind": kind,
            }),
            // The saldo before the page's first line and after its last; `first` and `last` say
            // whether that is the saldo at the start or the end of the selection.
            begin => json!({
                "date": if opens { from } else { earliest.map_or(from, |row| row.date) },
                "saldo": page_begin,
                "first": opens,
            }),
            end => json!({
                "date": if closes { to } else { latest.map_or(to, |row| row.date) },
                "saldo": latest.map_or(end, |row| row.saldo),
                "last": closes,
            }),
            rows,
            table => state,
            range => json!({ "van": query.van, "tot": query.tot }),
            kostenplaatsen => kostenplaats_options(&names),
        },
    )
    .into_response())
}

/// Writes the lines of an account page, with the saldo at the start and the end, as a table to
/// export.
fn export(
    locale: Locale,
    account: &str,
    boekjaar: &Boekjaar,
    [(from, begin), (to, end)]: [(Date, Cents); 2],
    rows: &[Row],
) -> laravel::Result<Table> {
    let mut table = Table::new(locale, "grootboek", boekjaar.label())?.columns(&[
        "description",
        "date",
        "entry",
        "kostenplaats",
        "debit",
        "credit",
        "saldo",
    ])?;
    table.title = format!("{} {account}", table.title);
    let edge = |table: &Table, key: &str, date: Date, saldo: Cents| -> laravel::Result<Vec<Cell>> {
        Ok(vec![
            Cell::Text(table.text(key)?),
            Cell::Text(date.to_string()),
            Cell::Empty,
            Cell::Empty,
            Cell::Empty,
            Cell::Empty,
            Cell::Cents(saldo),
        ])
    };
    let first = edge(&table, "beginsaldo", from, begin)?;
    table.rows.push(first);
    for row in rows {
        let amount = |cents: Cents| {
            if cents > Cents::ZERO {
                Cell::Cents(cents)
            } else {
                Cell::Empty
            }
        };
        table.rows.push(vec![
            Cell::Text(row.description.clone()),
            Cell::Text(row.date.to_string()),
            Cell::Text(row.number.clone()),
            row.kostenplaats.clone().map_or(Cell::Empty, Cell::Text),
            amount(row.debit),
            amount(row.credit),
            Cell::Cents(row.saldo),
        ]);
    }
    let last = edge(&table, "eindsaldo", to, end)?;
    table.rows.push(last);
    Ok(table)
}

/// The kostenplaatsen a filter offers, by number: id, number and name.
fn kostenplaats_options(labels: &HashMap<KostenplaatsId, String>) -> Vec<Value> {
    let mut options: Vec<(&KostenplaatsId, &String)> = labels.iter().collect();
    options.sort_by(|a, b| a.1.cmp(b.1));
    options
        .into_iter()
        .map(|(id, label)| {
            let (number, name) = label.split_once(' ').unwrap_or((label, ""));
            json!({ "value": id.to_string(), "number": number, "name": name })
        })
        .collect()
}

/// Writes the grootboek of `boekjaar`, every account with its eindsaldo by kind, as a table to
/// export.
///
/// # Errors
///
/// Returns the database's error and a `500` when the strings lack a key.
pub(crate) async fn table(boekjaar: &Boekjaar, locale: Locale) -> laravel::Result<Table> {
    let saldi = report::saldi(boekjaar, boekjaar).await?;
    let mut table = Table::new(locale, "grootboek", boekjaar.label())?.columns(&["account", "kind", "eindsaldo"])?;
    for kind in KINDS {
        let word = table.kind(kind)?;
        for saldo in saldi.iter().filter(|saldo| saldo.kind() == kind) {
            let cents = saldo.cents;
            table.rows.push(vec![
                Cell::Text(format!(
                    "{} {}",
                    saldo.number,
                    account_name(locale, &saldo.name, &saldo.name_en)
                )),
                Cell::Text(word.clone()),
                Cell::Cents(if kind.debit_side() { cents } else { cents.negated() }),
            ]);
        }
    }

    Ok(table)
}
