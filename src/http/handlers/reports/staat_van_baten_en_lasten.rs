// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Staat van baten en lasten: the baten and the lasten of the boekjaar beside the prior year,
//! their result and the resultaatbestemming below it.

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use opencash_money::Cents;
use serde_json::json;

use super::export::{Cell, Table};
use super::{Prior, ReportQuery, account_name, bestuurders, groups, prior_boekjaar};
use crate::models::Boekjaren;
use crate::models::Locale;
use crate::models::report::{self, AccountSaldo, Resultaat};
use crate::models::xaf_switch::{self, PriorYear};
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
    let mut imported = xaf_switch::prior_year(boekjaren.shown()).await?;
    let (prior, previous, previous_result) = prior(&boekjaren, imported.as_mut()).await?;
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

/// Returns the prior year of the boekjaar `boekjaren` shows, with its saldi and result: the boekjaar
/// before, or for a first boekjaar the boekjaar of its read-in XAF; none when OpenCash has neither.
async fn prior<'a>(
    boekjaren: &'a Boekjaren,
    imported: Option<&'a mut PriorYear>,
) -> laravel::Result<(Option<Prior<'a>>, Option<Vec<AccountSaldo>>, Option<Resultaat>)> {
    if let Some(boekjaar) = prior_boekjaar(boekjaren) {
        return Ok((
            Some(Prior::Boekjaar(boekjaar)),
            Some(report::saldi(boekjaar, boekjaren.shown()).await?),
            Some(report::result(boekjaar).await?),
        ));
    }
    // NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-18 on #107): the boekjaar of a read-in XAF is
    // the prior year of the first one.
    Ok(match imported {
        Some(year) => (
            Some(Prior::Imported(&year.label)),
            Some(std::mem::take(&mut year.saldi)),
            Some(year.result),
        ),
        None => (None, None, None),
    })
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
    let mut imported = xaf_switch::prior_year(boekjaren.shown()).await?;
    let (_, previous, previous_result) = prior(boekjaren, imported.as_mut()).await?;
    let side = |kind| groups(&saldi, previous.as_deref(), &report::CATEGORIES, locale, &[kind]);
    let (baten, lasten) = (side(AccountKind::Baten), side(AccountKind::Lasten));
    let mut table = Table::new(locale, "staatVanBatenEnLasten", boekjaren.shown().label())?
        .columns(&["account", "kind", "amount", "previous"])?;
    let previous_cell = |cents: Option<i64>| -> laravel::Result<Cell> {
        Ok(match cents {
            Some(cents) => Cell::Cents(Cents::new(cents)?),
            None => Cell::Empty,
        })
    };
    let heading = |text: String| vec![Cell::Text(text), Cell::Empty, Cell::Empty, Cell::Empty];
    for (kind, side) in [(AccountKind::Baten, &baten), (AccountKind::Lasten, &lasten)] {
        let word = table.kind(kind)?;
        for group in side {
            table.rows.push(heading(group.heading.clone()));
            for line in &group.lines {
                table.rows.push(vec![
                    Cell::Text(format!("{} {}", line.number, line.name)),
                    Cell::Text(word.clone()),
                    Cell::Cents(Cents::new(line.cents)?),
                    previous_cell(line.previous)?,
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
            Cell::Cents(Cents::new(cents)?),
            previous_cell(previous)?,
        ]);
    }
    table.rows.push(vec![
        Cell::Text(table.text("result")?),
        Cell::Empty,
        Cell::Cents(Cents::new(result.saldo)?),
        previous_cell(before.map(|result| result.saldo))?,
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
                Cell::Cents(Cents::new(line.cents)?),
                Cell::Empty,
            ]);
        }
    }
    table.signers = bestuurders(boekjaren.shown().vereniging_id).await?;

    Ok(table)
}
