// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Saldibalans: the saldo of every account at the end of the boekjaar, on the debit or the
//! credit side, with the totals of both sides.

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde_json::json;

use super::export::{Cell, Table, money};
use super::{ReportQuery, account_name};
use crate::http::handlers::home;
use crate::http::handlers::language::Locale;
use crate::models::Boekjaren;
use crate::models::report;
use crate::models::{LedgerPolicy, User};

/// Shows the saldibalans of the boekjaar. The result of earlier boekjaren that no
/// resultaatbestemming has booked yet counts on the account of the result of the boekjaar, which
/// says how much of it is not yet appropriated.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<ReportQuery>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let boekjaren = Boekjaren::of(user.vereniging_id, query.boekjaar).await?;
    let saldi = report::saldi(boekjaren.shown()).await?;
    let earlier = report::earlier_result(boekjaren.shown()).await?;
    let carrier = report::result_account(user.vereniging_id).await?;
    // Credit positive, as a result reads: a profit not yet appropriated is positive.
    let unappropriated =
        |saldo: &report::AccountSaldo| (earlier != 0 && Some(saldo.account_id) == carrier).then_some(-earlier);
    let totals = report::saldibalans_totals(boekjaren.shown()).await?;
    let locale = Locale::of(&request);
    if let Some(format) = query.formaat {
        let mut table = Table::new(locale, "saldibalans", boekjaren.shown().label())?
            .columns(&["account", "kind", "debit", "credit"])?;
        for saldo in &saldi {
            let mut name = format!("{} {}", saldo.number, account_name(locale, &saldo.name, &saldo.name_en));
            if let Some(cents) = unappropriated(saldo) {
                name = format!("{name} ({} {})", table.text("unappropriated")?, money(cents, locale));
            }
            let row = vec![
                Cell::Text(name),
                Cell::Text(table.kind(saldo.kind())?),
                Cell::Cents(saldo.cents.max(0)),
                Cell::Cents((-saldo.cents).max(0)),
            ];
            table.rows.push(row);
        }
        let total = vec![
            Cell::Text(table.text("total")?),
            Cell::Empty,
            Cell::Cents(totals.debit),
            Cell::Cents(totals.credit),
        ];
        table.rows.push(total);
        return Ok(table.download(format)?.into_response());
    }
    let rows: Vec<_> = saldi
        .iter()
        .map(|saldo| {
            json!({
                "id": saldo.account_id,
                "number": saldo.number,
                "name": account_name(locale, &saldo.name, &saldo.name_en),
                "kind": saldo.kind(),
                "debit": saldo.cents.max(0),
                "credit": (-saldo.cents).max(0),
                "unappropriated": unappropriated(saldo),
            })
        })
        .collect();

    Ok(inertia::render(
        "Rapporten/Saldibalans",
        props! {
            shell => home::shell(&user).await?,
            boekjaren => boekjaren.props(),
            rows,
            total => json!({ "debit": totals.debit, "credit": totals.credit }),
        },
    )
    .into_response())
}
