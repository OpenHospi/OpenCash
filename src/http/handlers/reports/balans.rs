// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Balans: the activa, the eigen vermogen and the schulden at the end of the boekjaar.

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use opencash_money::Cents;
use serde_json::json;

use super::export::{Cell, Table};
use super::{Group, Line, Prior, ReportQuery, bestuurders, groups, prior_boekjaar, total};
use crate::models::Locale;
use crate::models::report;
use crate::models::{AccountKind, Boekjaren, LedgerPolicy, User, Vereniging};

/// Shows the balans of the boekjaar: the activa debit positive, the passiva credit positive, each
/// under its RGS category after the omslagcode. The result of the boekjaar shows on the account of
/// the result, beside what earlier boekjaren left unappropriated, so both sides are equal.
// NOTE: BW 2:364 (the layout), 2:373 lid 1 onder g (the result not yet appropriated shows apart)
// and 2:48 lid 1 (the bestuurders sign the balans).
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
    let result = report::result(boekjaren.shown()).await?.saldo;
    let carrier = report::result_account(boekjaren.shown()).await?;
    // NOTE: #88: a first boekjaar compares with its beginbalans, the balans the vereniging ended
    // the boekjaar before OpenCash with.
    let (prior, previous, previous_result) = match prior_boekjaar(&boekjaren) {
        Some(boekjaar) => (
            Some(Prior::Boekjaar(boekjaar)),
            Some(report::saldi(boekjaar, boekjaren.shown()).await?),
            report::result(boekjaar).await?.saldo,
        ),
        None => {
            let beginbalans = report::beginbalans(boekjaren.shown()).await?;
            let prior = (!beginbalans.is_empty()).then_some(Prior::Beginbalans);
            (prior, prior.is_some().then_some(beginbalans), 0)
        }
    };
    let locale = Locale::of(&request);
    let activa = groups(
        &saldi,
        previous.as_deref(),
        &report::BALANS_CATEGORIES,
        locale,
        &[AccountKind::Bezitting],
    );
    let mut passiva = groups(
        &saldi,
        previous.as_deref(),
        &report::BALANS_CATEGORIES,
        locale,
        &[AccountKind::EigenVermogen, AccountKind::Schuld],
    );
    if result != 0 || previous_result != 0 {
        let previous_result = previous.is_some().then_some(previous_result);
        add_result(&mut passiva, carrier, result, previous_result, locale)?;
    }
    // NOTE: docs/ARCHITECTURE.md 4.8: the floor of the buffer is a setting on the algemene reserve
    // (RGS BEivOvrAlr) that warns and never blocks.
    let reserve: i64 = -saldi
        .iter()
        .filter(|saldo| saldo.rgs_code.starts_with("BEivOvrAlr"))
        .map(|saldo| saldo.cents)
        .sum::<i64>();
    let floor = Vereniging::buffer_floor(user.vereniging_id)
        .await?
        .map(|floor| json!({ "cents": floor, "reserve": reserve, "below": reserve < floor }));
    let ((activa_total, activa_previous), (passiva_total, passiva_previous)) = (total(&activa), total(&passiva));
    let totals = json!({
        "activa": activa_total,
        "passiva": passiva_total,
        "previous": previous.is_some().then(|| json!({ "activa": activa_previous, "passiva": passiva_previous })),
    });

    Ok(inertia::render(
        "Rapporten/Balans",
        props! {
            boekjaren => boekjaren.props(),
            activa,
            passiva,
            totals,
            prior => Prior::props(prior.as_ref()),
            floor,
        },
    )
    .into_response())
}

/// Adds the result of the boekjaar, and of the prior year when given, to the line of the account
/// of the result, or as a line of its own under the eigen vermogen when that account has no saldo
/// in either year.
fn add_result(
    passiva: &mut Vec<Group>,
    carrier: Option<crate::models::AccountId>,
    result: i64,
    previous: Option<i64>,
    locale: Locale,
) -> laravel::Result<()> {
    if let Some(line) = passiva
        .iter_mut()
        .flat_map(|group| &mut group.lines)
        .find(|line| line.id.is_some() && line.id == carrier)
    {
        line.cents += result;
        if let Some(previous) = previous {
            *line.previous.get_or_insert(0) += previous;
        }
        return Ok(());
    }
    let label = Table::new(locale, "balans", String::new())?.text("resultBoekjaar")?;
    let line = Line {
        id: carrier,
        number: String::new(),
        name: label,
        cents: result,
        previous,
    };
    let place = report::category(&report::BALANS_CATEGORIES, "BEiv");
    match passiva
        .iter_mut()
        .find(|group| group.place.is_some() && group.place == place)
    {
        Some(group) => group.lines.push(line),
        None => {
            let (_, nl, en) = report::BALANS_CATEGORIES[place.or_abort(500)?];
            passiva.push(Group {
                place,
                heading: super::account_name(locale, nl, en).to_owned(),
                lines: vec![line],
            });
            passiva.sort_by_key(|group| group.place.unwrap_or(usize::MAX));
        }
    }

    Ok(())
}

/// Writes the balans of the boekjaar `boekjaren` shows, beside the prior one, with a line per
/// bestuurder to sign, as a table to export.
///
/// # Errors
///
/// Returns the database's error, a key error when a name does not decrypt, and a `500` when the
/// strings lack a key.
pub(crate) async fn table(boekjaren: &Boekjaren, locale: Locale) -> laravel::Result<Table> {
    let saldi = report::saldi(boekjaren.shown(), boekjaren.shown()).await?;
    let result = report::result(boekjaren.shown()).await?.saldo;
    let carrier = report::result_account(boekjaren.shown()).await?;
    // NOTE: #88: a first boekjaar compares with its beginbalans, the balans the vereniging ended
    // the boekjaar before OpenCash with.
    let (_, previous, previous_result) = match prior_boekjaar(boekjaren) {
        Some(boekjaar) => (
            Some(Prior::Boekjaar(boekjaar)),
            Some(report::saldi(boekjaar, boekjaren.shown()).await?),
            report::result(boekjaar).await?.saldo,
        ),
        None => {
            let beginbalans = report::beginbalans(boekjaren.shown()).await?;
            let prior = (!beginbalans.is_empty()).then_some(Prior::Beginbalans);
            (prior, prior.is_some().then_some(beginbalans), 0)
        }
    };
    let activa = groups(
        &saldi,
        previous.as_deref(),
        &report::BALANS_CATEGORIES,
        locale,
        &[AccountKind::Bezitting],
    );
    let mut passiva = groups(
        &saldi,
        previous.as_deref(),
        &report::BALANS_CATEGORIES,
        locale,
        &[AccountKind::EigenVermogen, AccountKind::Schuld],
    );
    if result != 0 || previous_result != 0 {
        let previous_result = previous.is_some().then_some(previous_result);
        add_result(&mut passiva, carrier, result, previous_result, locale)?;
    }
    let mut table =
        Table::new(locale, "balans", boekjaren.shown().label())?.columns(&["account", "amount", "previous"])?;
    let previous_cell = |cents: Option<i64>| -> laravel::Result<Cell> {
        Ok(match cents {
            Some(cents) => Cell::Cents(Cents::new(cents)?),
            None => Cell::Empty,
        })
    };
    for (key, side) in [("activa", &activa), ("passiva", &passiva)] {
        table
            .rows
            .push(vec![Cell::Text(table.text(key)?), Cell::Empty, Cell::Empty]);
        for group in side.iter() {
            table
                .rows
                .push(vec![Cell::Text(group.heading.clone()), Cell::Empty, Cell::Empty]);
            for line in &group.lines {
                let name = if line.number.is_empty() {
                    line.name.clone()
                } else {
                    format!("{} {}", line.number, line.name)
                };
                table.rows.push(vec![
                    Cell::Text(name),
                    Cell::Cents(Cents::new(line.cents)?),
                    previous_cell(line.previous)?,
                ]);
            }
        }
        let label = format!("{} {}", table.text("total")?, table.text(key)?.to_lowercase());
        let (cents, previous) = total(side);
        table.rows.push(vec![
            Cell::Text(label),
            Cell::Cents(Cents::new(cents)?),
            previous_cell(previous)?,
        ]);
    }
    table.signers = bestuurders(boekjaren.shown().vereniging_id).await?;

    Ok(table)
}
