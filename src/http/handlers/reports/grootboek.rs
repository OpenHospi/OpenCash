// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Grootboek: the saldo of every account, and per account its lines in the boekjaar.

use std::collections::HashMap;

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde_json::json;

use super::export::{Cell, Table};
use super::{Boekjaren, ReportQuery, account_name, kostenplaats_names};
use crate::http::handlers::home;
use crate::http::handlers::language::Locale;
use crate::models::report::{self, Nature};
use crate::models::{Account, AccountId, AccountKind, JournalEntry, JournalEntryId, LedgerPolicy, User};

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
    let saldi = report::saldi(boekjaren.shown()).await?;
    let locale = Locale::of(&request);
    if let Some(format) = query.formaat {
        let mut table =
            Table::new(locale, "grootboek", boekjaren.shown().label())?.columns(&["account", "kind", "eindsaldo"])?;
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
        return Ok(table.download(format)?.into_response());
    }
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

/// Shows one account in the boekjaar: its beginsaldo, every line with the saldo after it, and its
/// eindsaldo, debit positive.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<AccountId>,
    Query(query): Query<ReportQuery>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let account = Account::query()
        .filter(Account::vereniging_id.eq(vereniging) & Account::id.eq(id))
        .first_or_fail()
        .await?;
    let kind = Nature::of(vereniging, id).await?.kind();
    let boekjaren = Boekjaren::of(vereniging, query.boekjaar).await?;
    let boekjaar = boekjaren.shown();
    let begin = report::beginsaldo(boekjaar, id).await?;
    let lines = report::account_lines(boekjaar, id, begin).await?;
    let entry_ids: Vec<JournalEntryId> = lines.iter().map(|line| line.journal_entry_id).collect();
    let entries = JournalEntry::query()
        .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::id.is_in(&entry_ids))
        .get()
        .await?;
    let mut descriptions = HashMap::with_capacity(entries.len());
    for entry in &entries {
        descriptions.insert(entry.id, entry.decrypt_description().await?);
    }
    let names = kostenplaats_names(vereniging).await?;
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
        let name = format!(
            "{} {}",
            account.number,
            account_name(locale, &account.name, &account.name_en)
        );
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
        let first = edge(&table, "beginsaldo", boekjaar.starts_on, begin)?;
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
        let last = edge(&table, "eindsaldo", boekjaar.ends_on, end)?;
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
                "name": account_name(locale, &account.name, &account.name_en),
                "kind": kind,
            }),
            boekjaren => boekjaren.props(),
            begin => json!({ "date": boekjaar.starts_on, "saldo": begin }),
            end => json!({ "date": boekjaar.ends_on, "saldo": end }),
            lines => rows,
        },
    )
    .into_response())
}
