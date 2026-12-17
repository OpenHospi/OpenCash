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
use crate::models::Boekjaren;
use crate::models::report;
use crate::models::{AccountKind, LedgerPolicy, User};

/// Shows the baten (credit positive) and the lasten (debit positive) of the boekjaar per account,
/// their totals and the result.
// NOTE: BW 2:362 lid 1 and 2:377: the staat van baten en lasten shows the baten and lasten of the
// boekjaar and its result; RGS 3.9 decides which side each account is on.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<ReportQuery>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let boekjaren = Boekjaren::of(user.vereniging_id, query.boekjaar).await?;
    let saldi = report::saldi(boekjaren.shown()).await?;
    let result = report::result(boekjaren.shown()).await?;
    let locale = Locale::of(&request);
    if let Some(format) = query.formaat {
        let mut table = Table::new(locale, "staatVanBatenEnLasten", boekjaren.shown().label())?
            .columns(&["account", "kind", "amount"])?;
        for kind in [AccountKind::Baten, AccountKind::Lasten] {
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
        return Ok(table.download(format)?.into_response());
    }
    let side = |kind: AccountKind| {
        saldi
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
