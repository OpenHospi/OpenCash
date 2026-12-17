// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Staat van baten en lasten: the baten and the lasten of the boekjaar and their result.

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde_json::json;

use super::export::{Cell, Table};
use super::{ReportQuery, account_name};
use crate::http::handlers::home;
use crate::http::handlers::language::Locale;
use crate::models::report;
use crate::models::{AccountKind, LedgerPolicy, User};
use crate::models::{Boekjaar, Boekjaren};

/// Shows the baten (credit positive) and the lasten (debit positive) of the boekjaar per account,
/// grouped under their RGS category, their totals and the result.
// NOTE: BW 2:362 lid 1 and 2:377: the staat van baten en lasten shows the baten and lasten of the
// boekjaar and its result; RGS 3.9 decides which side each account is on.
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
    let side = |kind: AccountKind| {
        groups(&saldi, kind, locale)
            .into_iter()
            .map(|(_, heading, members)| {
                let lines: Vec<_> = members
                    .into_iter()
                    .map(|saldo| {
                        json!({
                            "id": saldo.account_id,
                            "number": saldo.number,
                            "name": account_name(locale, &saldo.name, &saldo.name_en),
                            "cents": if kind.debit_side() { saldo.cents } else { -saldo.cents },
                        })
                    })
                    .collect();
                json!({ "heading": heading, "lines": lines })
            })
            .collect::<Vec<_>>()
    };

    Ok(inertia::render(
        "Rapporten/StaatVanBatenEnLasten",
        props! {
            shell => home::shell(&user).await?,
            boekjaren => boekjaren.props(),
            baten => side(AccountKind::Baten),
            lasten => side(AccountKind::Lasten),
            totals => json!({ "baten": result.baten, "lasten": result.lasten, "result": result.saldo }),
        },
    )
    .into_response())
}

/// Writes the staat van baten en lasten of `boekjaar` as a table to export.
///
/// # Errors
///
/// Returns the database's error and a `500` when the strings lack a key.
pub(crate) async fn table(boekjaar: &Boekjaar, locale: Locale) -> laravel::Result<Table> {
    let saldi = report::saldi(boekjaar).await?;
    let result = report::result(boekjaar).await?;
    let mut table =
        Table::new(locale, "staatVanBatenEnLasten", boekjaar.label())?.columns(&["account", "kind", "amount"])?;
    for kind in [AccountKind::Baten, AccountKind::Lasten] {
        let word = table.kind(kind)?;
        for (_, heading, members) in groups(&saldi, kind, locale) {
            table.rows.push(vec![Cell::Text(heading), Cell::Empty, Cell::Empty]);
            for saldo in members {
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
    }
    for (key, cents) in [
        ("baten", result.baten),
        ("lasten", result.lasten),
        ("result", result.saldo),
    ] {
        let label = format!("{} {}", table.text("total")?, table.text(key)?.to_lowercase());
        let label = if key == "result" { table.text(key)? } else { label };
        table
            .rows
            .push(vec![Cell::Text(label), Cell::Empty, Cell::Cents(cents)]);
    }

    Ok(table)
}

/// Each side's accounts per category, in the order of the categories; an account whose code has no
/// category comes last under its own code.
fn groups(
    saldi: &[report::AccountSaldo],
    kind: AccountKind,
    locale: Locale,
) -> Vec<(Option<usize>, String, Vec<&report::AccountSaldo>)> {
    let mut groups: Vec<(Option<usize>, String, Vec<&report::AccountSaldo>)> = Vec::new();
    for saldo in saldi.iter().filter(|saldo| saldo.kind() == kind) {
        let place = report::category(&saldo.rgs_code);
        let heading = place.map_or_else(
            || saldo.rgs_code.get(..4).unwrap_or(&saldo.rgs_code).to_owned(),
            |place| {
                let (_, nl, en) = report::CATEGORIES[place];
                match locale {
                    Locale::Nl => nl.to_owned(),
                    Locale::En => en.to_owned(),
                }
            },
        );
        match groups.iter_mut().find(|group| group.1 == heading) {
            Some(group) => group.2.push(saldo),
            None => groups.push((place, heading, vec![saldo])),
        }
    }
    groups.sort_by_key(|group| group.0.unwrap_or(usize::MAX));

    groups
}
