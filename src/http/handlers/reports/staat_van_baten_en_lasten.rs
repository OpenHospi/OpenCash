// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Staat van baten en lasten: the baten and the lasten of the boekjaar beside the prior year,
//! their result and the resultaatbestemming below it.

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde_json::json;

use super::export::{Cell, Table};
use super::{Prior, ReportQuery, account_name, bestuurders, groups, prior_boekjaar};
use crate::http::handlers::home;
use crate::http::handlers::language::Locale;
use crate::models::Boekjaren;
use crate::models::report;
use crate::models::{AccountKind, LedgerPolicy, User};

/// Shows the baten (credit positive) and the lasten (debit positive) of the boekjaar per account,
/// grouped under their RGS category, their totals, the result and the resultaatbestemming, each
/// beside the prior boekjaar when OpenCash holds it.
// NOTE: BW 2:362 lid 1 and 2:377: the staat van baten en lasten shows the baten and lasten of the
// boekjaar and its result; RGS 3.9 decides which side each account is on, after its omslagcode.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<ReportQuery>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let boekjaren = Boekjaren::of(user.vereniging_id, query.boekjaar).await?;
    if let Some(format) = query.formaat {
        return Ok(table(&boekjaren, Locale::of(&request))
            .await?
            .download(format)?
            .into_response());
    }
    let saldi = report::saldi(boekjaren.shown(), boekjaren.shown()).await?;
    let result = report::result(boekjaren.shown()).await?;
    let bestemming = report::resultaatbestemming(boekjaren.shown()).await?;
    // A first boekjaar has no prior year in OpenCash, so its column stays empty.
    let prior = prior_boekjaar(&boekjaren);
    let (previous, previous_result) = match prior {
        Some(boekjaar) => (
            Some(report::saldi(boekjaar, boekjaren.shown()).await?),
            Some(report::result(boekjaar).await?),
        ),
        None => (None, None),
    };
    let prior = prior.map(Prior::Boekjaar);
    let locale = Locale::of(&request);
    let side = |kind| groups(&saldi, previous.as_deref(), &report::CATEGORIES, locale, &[kind]);
    let (baten, lasten) = (side(AccountKind::Baten), side(AccountKind::Lasten));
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
    let totals = json!({
        "baten": result.baten,
        "lasten": result.lasten,
        "result": result.saldo,
        "previous": previous_result.map(|result| {
            json!({ "baten": result.baten, "lasten": result.lasten, "result": result.saldo })
        }),
    });

    Ok(inertia::render(
        "Rapporten/StaatVanBatenEnLasten",
        props! {
            shell => home::shell(&user).await?,
            boekjaren => boekjaren.props(),
            baten,
            lasten,
            totals,
            prior => Prior::props(prior.as_ref()),
            bestemming,
        },
    )
    .into_response())
}

/// Writes the staat van baten en lasten of the boekjaar `boekjaren` shows, beside the prior one, with a line per
/// bestuurder to sign, as a table to export.
///
/// # Errors
///
/// Returns the database's error, a key error when a name does not decrypt, and a `500` when the
/// strings lack a key.
pub(crate) async fn table(boekjaren: &Boekjaren, locale: Locale) -> laravel::Result<Table> {
    let saldi = report::saldi(boekjaren.shown(), boekjaren.shown()).await?;
    let result = report::result(boekjaren.shown()).await?;
    let bestemming = report::resultaatbestemming(boekjaren.shown()).await?;
    // A first boekjaar has no prior year in OpenCash, so its column stays empty.
    let prior = prior_boekjaar(boekjaren);
    let (previous, previous_result) = match prior {
        Some(boekjaar) => (
            Some(report::saldi(boekjaar, boekjaren.shown()).await?),
            Some(report::result(boekjaar).await?),
        ),
        None => (None, None),
    };
    let side = |kind| groups(&saldi, previous.as_deref(), &report::CATEGORIES, locale, &[kind]);
    let (baten, lasten) = (side(AccountKind::Baten), side(AccountKind::Lasten));
    let mut table = Table::new(locale, "staatVanBatenEnLasten", boekjaren.shown().label())?
        .columns(&["account", "kind", "amount", "previous"])?;
    let previous_cell = |cents: Option<i64>| cents.map_or(Cell::Empty, Cell::Cents);
    let heading = |text: String| vec![Cell::Text(text), Cell::Empty, Cell::Empty, Cell::Empty];
    for (kind, side) in [(AccountKind::Baten, &baten), (AccountKind::Lasten, &lasten)] {
        let word = table.kind(kind)?;
        for group in side {
            table.rows.push(heading(group.heading.clone()));
            for line in &group.lines {
                table.rows.push(vec![
                    Cell::Text(format!("{} {}", line.number, line.name)),
                    Cell::Text(word.clone()),
                    Cell::Cents(line.cents),
                    previous_cell(line.previous),
                ]);
            }
        }
    }
    let before = previous_result.as_ref();
    for (key, cents, previous) in [
        ("baten", result.baten, before.map(|result| result.baten)),
        ("lasten", result.lasten, before.map(|result| result.lasten)),
    ] {
        let label = format!("{} {}", table.text("total")?, table.text(key)?.to_lowercase());
        table.rows.push(vec![
            Cell::Text(label),
            Cell::Empty,
            Cell::Cents(cents),
            previous_cell(previous),
        ]);
    }
    table.rows.push(vec![
        Cell::Text(table.text("result")?),
        Cell::Empty,
        Cell::Cents(result.saldo),
        previous_cell(before.map(|result| result.saldo)),
    ]);
    if !bestemming.is_empty() {
        table.rows.push(heading(table.text("resultaatbestemming")?));
        for line in &bestemming {
            table.rows.push(vec![
                Cell::Text(format!(
                    "{} {}",
                    line.number,
                    account_name(locale, &line.name, &line.name_en)
                )),
                Cell::Text(table.kind(AccountKind::EigenVermogen)?),
                Cell::Cents(line.cents),
                Cell::Empty,
            ]);
        }
    }
    table.signers = bestuurders(boekjaren.shown().vereniging_id).await?;

    Ok(table)
}
