// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Staat van baten en lasten: the baten and the lasten of the boekjaar, their result and the
//! resultaatbestemming below it.

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde_json::json;

use super::export::{Cell, Table};
use super::{ReportQuery, account_name, bestuurders, groups};
use crate::http::handlers::home;
use crate::http::handlers::language::Locale;
use crate::models::report;
use crate::models::{AccountKind, LedgerPolicy, User};
use crate::models::{Boekjaar, Boekjaren};

/// Shows the baten (credit positive) and the lasten (debit positive) of the boekjaar per account,
/// grouped under their RGS category, their totals, the result and the resultaatbestemming.
// NOTE: BW 2:362 lid 1 and 2:377: the staat van baten en lasten shows the baten and lasten of the
// boekjaar and its result; RGS 3.9 decides which side each account is on, after its omslagcode.
pub async fn show(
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
    let saldi = report::saldi(boekjaren.shown()).await?;
    let result = report::result(boekjaren.shown()).await?;
    let bestemming = report::resultaatbestemming(boekjaren.shown()).await?;
    let baten = groups(&saldi, &report::CATEGORIES, locale, &[AccountKind::Baten]);
    let lasten = groups(&saldi, &report::CATEGORIES, locale, &[AccountKind::Lasten]);
    let bestemming: Vec<_> = bestemming
        .iter()
        .map(|line| {
            json!({
                "id": line.account_id,
                "number": line.number,
                "name": account_name(locale, &line.name, &line.name_en),
                "cents": line.cents,
            })
        })
        .collect();

    Ok(inertia::render(
        "Rapporten/StaatVanBatenEnLasten",
        props! {
            shell => home::shell(&user).await?,
            boekjaren => boekjaren.props(),
            baten,
            lasten,
            totals => json!({ "baten": result.baten, "lasten": result.lasten, "result": result.saldo }),
            bestemming,
        },
    )
    .into_response())
}

/// Writes the staat van baten en lasten of `boekjaar`, with its resultaatbestemming and a line per
/// bestuurder to sign, as a table to export.
///
/// # Errors
///
/// Returns the database's error, a key error when a name does not decrypt, and a `500` when the
/// strings lack a key.
pub(crate) async fn table(boekjaar: &Boekjaar, locale: Locale) -> laravel::Result<Table> {
    let saldi = report::saldi(boekjaar).await?;
    let result = report::result(boekjaar).await?;
    let bestemming = report::resultaatbestemming(boekjaar).await?;
    let baten = groups(&saldi, &report::CATEGORIES, locale, &[AccountKind::Baten]);
    let lasten = groups(&saldi, &report::CATEGORIES, locale, &[AccountKind::Lasten]);
    let mut table =
        Table::new(locale, "staatVanBatenEnLasten", boekjaar.label())?.columns(&["account", "kind", "amount"])?;
    for (kind, side) in [(AccountKind::Baten, &baten), (AccountKind::Lasten, &lasten)] {
        let word = table.kind(kind)?;
        for group in side {
            table
                .rows
                .push(vec![Cell::Text(group.heading.clone()), Cell::Empty, Cell::Empty]);
            for line in &group.lines {
                table.rows.push(vec![
                    Cell::Text(format!("{} {}", line.number, line.name)),
                    Cell::Text(word.clone()),
                    Cell::Cents(line.cents),
                ]);
            }
        }
    }
    for (key, cents) in [("baten", result.baten), ("lasten", result.lasten)] {
        let label = format!("{} {}", table.text("total")?, table.text(key)?.to_lowercase());
        table
            .rows
            .push(vec![Cell::Text(label), Cell::Empty, Cell::Cents(cents)]);
    }
    table.rows.push(vec![
        Cell::Text(table.text("result")?),
        Cell::Empty,
        Cell::Cents(result.saldo),
    ]);
    if !bestemming.is_empty() {
        table.rows.push(vec![
            Cell::Text(table.text("resultaatbestemming")?),
            Cell::Empty,
            Cell::Empty,
        ]);
        for line in &bestemming {
            table.rows.push(vec![
                Cell::Text(format!(
                    "{} {}",
                    line.number,
                    account_name(locale, &line.name, &line.name_en)
                )),
                Cell::Text(table.kind(AccountKind::EigenVermogen)?),
                Cell::Cents(line.cents),
            ]);
        }
    }
    table.signers = bestuurders(boekjaar.vereniging_id).await?;

    Ok(table)
}
