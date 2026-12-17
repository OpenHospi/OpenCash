// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Balans: the activa, the eigen vermogen and the schulden at the end of the boekjaar.

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde_json::json;

use super::export::{Cell, Table};
use super::{Group, Line, ReportQuery, bestuurders, groups, total};
use crate::http::handlers::home;
use crate::http::handlers::language::Locale;
use crate::models::report;
use crate::models::{AccountKind, Boekjaar, Boekjaren, LedgerPolicy, User, Vereniging};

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
    let locale = Locale::of(&request);
    if let Some(format) = query.formaat {
        return Ok(table(boekjaren.shown(), locale)
            .await?
            .download(format)?
            .into_response());
    }
    let saldi = report::saldi(boekjaren.shown()).await?;
    let (activa, passiva) = sides(&saldi, boekjaren.shown(), locale).await?;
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
    let totals = json!({ "activa": total(&activa), "passiva": total(&passiva) });

    Ok(inertia::render(
        "Rapporten/Balans",
        props! {
            shell => home::shell(&user).await?,
            boekjaren => boekjaren.props(),
            activa,
            passiva,
            totals,
            floor,
        },
    )
    .into_response())
}

/// Adds the result of the boekjaar to the line of the account of the result, or as a line of its
/// own under the eigen vermogen when that account has no saldo yet.
fn add_result(
    passiva: &mut Vec<Group>,
    carrier: Option<crate::models::AccountId>,
    result: i64,
    locale: Locale,
) -> laravel::Result<()> {
    if let Some(line) = passiva
        .iter_mut()
        .flat_map(|group| &mut group.lines)
        .find(|line| line.id.is_some() && line.id == carrier)
    {
        line.cents += result;
        return Ok(());
    }
    let label = Table::new(locale, "balans", String::new())?.text("resultBoekjaar")?;
    let line = Line {
        id: carrier,
        number: String::new(),
        name: label,
        cents: result,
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

/// The activa and the passiva of `boekjaar`, the result of the boekjaar on the account of the
/// result, so both sides are equal.
async fn sides(
    saldi: &[report::AccountSaldo],
    boekjaar: &Boekjaar,
    locale: Locale,
) -> laravel::Result<(Vec<Group>, Vec<Group>)> {
    let result = report::result(boekjaar).await?.saldo;
    let carrier = report::result_account(boekjaar.vereniging_id).await?;
    let activa = groups(saldi, &report::BALANS_CATEGORIES, locale, &[AccountKind::Bezitting]);
    let mut passiva = groups(
        saldi,
        &report::BALANS_CATEGORIES,
        locale,
        &[AccountKind::EigenVermogen, AccountKind::Schuld],
    );
    if result != 0 {
        add_result(&mut passiva, carrier, result, locale)?;
    }

    Ok((activa, passiva))
}

/// Writes the balans of `boekjaar`, with a line per bestuurder to sign, as a table to export.
///
/// # Errors
///
/// Returns the database's error, a key error when a name does not decrypt, and a `500` when the
/// strings lack a key.
pub(crate) async fn table(boekjaar: &Boekjaar, locale: Locale) -> laravel::Result<Table> {
    let saldi = report::saldi(boekjaar).await?;
    let (activa, passiva) = sides(&saldi, boekjaar, locale).await?;
    let mut table = Table::new(locale, "balans", boekjaar.label())?.columns(&["account", "amount"])?;
    for (key, side) in [("activa", &activa), ("passiva", &passiva)] {
        table.rows.push(vec![Cell::Text(table.text(key)?), Cell::Empty]);
        for group in side.iter() {
            table.rows.push(vec![Cell::Text(group.heading.clone()), Cell::Empty]);
            for line in &group.lines {
                let name = if line.number.is_empty() {
                    line.name.clone()
                } else {
                    format!("{} {}", line.number, line.name)
                };
                table.rows.push(vec![Cell::Text(name), Cell::Cents(line.cents)]);
            }
        }
        let label = format!("{} {}", table.text("total")?, table.text(key)?.to_lowercase());
        table.rows.push(vec![Cell::Text(label), Cell::Cents(total(side))]);
    }
    table.signers = bestuurders(boekjaar.vereniging_id).await?;

    Ok(table)
}
