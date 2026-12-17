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
    let saldi = report::saldi(boekjaren.shown()).await?;
    let result = report::result(boekjaren.shown()).await?.saldo;
    let carrier = report::result_account(user.vereniging_id).await?;
    let locale = Locale::of(&request);
    let activa = groups(&saldi, &report::BALANS_CATEGORIES, locale, &[AccountKind::Bezitting]);
    let mut passiva = groups(
        &saldi,
        &report::BALANS_CATEGORIES,
        locale,
        &[AccountKind::EigenVermogen, AccountKind::Schuld],
    );
    if result != 0 {
        add_result(&mut passiva, carrier, result, locale)?;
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
    if let Some(format) = query.formaat {
        let mut table = Table::new(locale, "balans", boekjaren.shown().label())?.columns(&["account", "amount"])?;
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
        table.signers = bestuurders(user.vereniging_id).await?;
        return Ok(table.download(format)?.into_response());
    }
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
