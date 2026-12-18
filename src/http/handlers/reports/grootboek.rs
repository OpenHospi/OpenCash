// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Grootboek: the saldo of every account, and per account its lines in the boekjaar.

use std::collections::HashMap;

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde_json::{Value, json};

use super::export::{Cell, Format, Table};
use super::{ReportQuery, account_name};
use crate::http::handlers::home;
use crate::http::handlers::language::Locale;
use crate::models::report::{self, Nature, Selection};
use crate::models::{Account, AccountId, AccountKind, JournalEntry, JournalEntryId, LedgerPolicy, User};
use crate::models::{Boekjaar, BoekjaarId, Boekjaren, Kostenplaats, KostenplaatsId};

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
                        "cents": if kind.debit_side() { saldo.cents } else { -saldo.cents },
                    })
                })
                .collect();
            json!({ "kind": kind, "lines": lines })
        })
        .filter(|group| group["lines"].as_array().is_some_and(|lines| !lines.is_empty()))
        .collect();

    Ok(inertia::render(
        "Rapporten/Grootboek",
        props! { shell => home::shell(&user).await?, boekjaren => boekjaren.props(), groups },
    )
    .into_response())
}

/// Picks the boekjaar, the file to export to, and the lines an account page shows: a month of the
/// boekjaar (`2026-10`), one kostenplaats, and whether corrected entries stay out.
#[laravel::query]
pub struct AccountQuery {
    boekjaar: Option<BoekjaarId>,
    formaat: Option<Format>,
    periode: Option<String>,
    kostenplaats: Option<KostenplaatsId>,
    verberg: Option<bool>,
}

/// Shows one account in the boekjaar: the saldo before the selected lines, every selected line with
/// the saldo after it, and the saldo after them, debit positive.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<AccountId>,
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
    let months = months(boekjaar);
    let mut selection = Selection::whole(boekjaar);
    if let Some(period) = &query.periode {
        let (from, to) = months
            .iter()
            .find(|month| month.0 == *period)
            .map(|month| (month.1, month.2))
            .or_abort(404)?;
        (selection.from, selection.to) = (from, to);
    }
    if let Some(kostenplaats) = query.kostenplaats {
        names.contains_key(&kostenplaats).then_some(()).or_abort(404)?;
        selection.kostenplaats = Some(kostenplaats);
    }
    selection.hide_corrected = query.verberg == Some(true);
    let begin = report::opening(boekjaar, id, &selection).await?;
    let lines = report::account_lines(boekjaar, id, &selection, begin).await?;
    let entry_ids: Vec<JournalEntryId> = lines.iter().map(|line| line.journal_entry_id).collect();
    let entries = JournalEntry::query()
        .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::id.is_in(&entry_ids))
        .get()
        .await?;
    let mut descriptions = HashMap::with_capacity(entries.len());
    for entry in &entries {
        descriptions.insert(entry.id, entry.decrypt_description().await?);
    }
    let rows = lines
        .iter()
        .map(|line| {
            Ok(json!({
                "id": line.journal_entry_id,
                "number": boekjaar.entry_number(line.number),
                "date": line.booked_on,
                "description": descriptions.get(&line.journal_entry_id).or_abort(500)?,
                "kostenplaats": line.kostenplaats_id.and_then(|id| names.get(&id)),
                "debit": line.amount.max(0),
                "credit": (-line.amount).max(0),
                "saldo": line.saldo,
                "corrected": line.corrected,
            }))
        })
        .collect::<laravel::Result<Vec<_>>>()?;
    let end = lines.last().map_or(begin, |line| line.saldo);
    let locale = Locale::of(&request);
    if let Some(format) = query.formaat {
        let name = format!("{} {}", account.number, account_name(locale, &name, &name_en));
        let mut table = Table::new(locale, "grootboek", boekjaar.label())?.columns(&[
            "description",
            "date",
            "entry",
            "kostenplaats",
            "debit",
            "credit",
            "saldo",
        ])?;
        table.title = format!("{} {name}", table.title);
        let edge =
            |table: &Table, key: &str, date: laravel::time::civil::Date, saldo: i64| -> laravel::Result<Vec<Cell>> {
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
        let first = edge(&table, "beginsaldo", selection.from, begin)?;
        table.rows.push(first);
        for line in &lines {
            table.rows.push(vec![
                Cell::Text(descriptions.get(&line.journal_entry_id).or_abort(500)?.clone()),
                Cell::Text(line.booked_on.to_string()),
                Cell::Text(boekjaar.entry_number(line.number)),
                line.kostenplaats_id
                    .and_then(|id| names.get(&id))
                    .map_or(Cell::Empty, |name| Cell::Text(name.clone())),
                if line.amount > 0 {
                    Cell::Cents(line.amount)
                } else {
                    Cell::Empty
                },
                if line.amount < 0 {
                    Cell::Cents(-line.amount)
                } else {
                    Cell::Empty
                },
                Cell::Cents(line.saldo),
            ]);
        }
        let last = edge(&table, "eindsaldo", selection.to, end)?;
        table.rows.push(last);
        return Ok(table.download(format)?.into_response());
    }

    Ok(inertia::render(
        "Rapporten/Rekening",
        props! {
            shell => home::shell(&user).await?,
            account => json!({
                "id": account.id,
                "number": account.number,
                "name": account_name(locale, &name, &name_en),
                "kind": kind,
            }),
            boekjaren => boekjaren.props(),
            begin => json!({ "date": selection.from, "saldo": begin }),
            end => json!({ "date": selection.to, "saldo": end }),
            lines => rows,
            periods => months.iter().map(|month| &month.0).collect::<Vec<_>>(),
            kostenplaatsen => kostenplaats_options(&names),
            filters => json!({
                "period": query.periode,
                "kostenplaats": selection.kostenplaats,
                "hideCorrected": selection.hide_corrected,
            }),
        },
    )
    .into_response())
}

/// The months of a boekjaar as `2026-09` with their first and last day inside the boekjaar.
fn months(boekjaar: &Boekjaar) -> Vec<(String, Date, Date)> {
    let mut months = Vec::new();
    let mut from = boekjaar.starts_on;
    while from <= boekjaar.ends_on {
        let to = from.last_of_month().min(boekjaar.ends_on);
        months.push((format!("{:04}-{:02}", from.year(), from.month()), from, to));
        match to.tomorrow() {
            Ok(next) => from = next,
            Err(_) => break,
        }
    }

    months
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
            table.rows.push(vec![
                Cell::Text(format!(
                    "{} {}",
                    saldo.number,
                    account_name(locale, &saldo.name, &saldo.name_en)
                )),
                Cell::Text(word.clone()),
                Cell::Cents(if kind.debit_side() { saldo.cents } else { -saldo.cents }),
            ]);
        }
    }

    Ok(table)
}
