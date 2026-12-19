// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Saldibalans: the saldo of every account at the end of the boekjaar, on the debit or the
//! credit side, with the totals of both sides.

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use opencash_money::Cents;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::export::{Cell, Table};
use super::{ReportQuery, account_name, previous_saldi};
use crate::models::Locale;
use crate::models::report;
use crate::models::{AccountId, Boekjaar, Boekjaren};
use crate::models::{LedgerPolicy, User};

/// Narrows the saldibalans to a set of accounts.
#[laravel::query]
pub struct Narrow {
    rekeningen: Option<Rekeningen>,
}

/// The accounts the saldibalans narrows to: the debiteuren that make up Te ontvangen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum Rekeningen {
    Debiteuren,
}

/// Shows the saldibalans of the boekjaar. The result of earlier boekjaren that no
/// resultaatbestemming has booked yet counts on the account of the result of the boekjaar, which
/// says how much of it is not yet appropriated.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<ReportQuery>,
    Query(narrow): Query<Narrow>,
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
    let mut saldi = report::saldi(boekjaren.shown(), boekjaren.shown()).await?;
    let earlier = report::earlier_result(boekjaren.shown()).await?;
    let carrier = report::result_account(boekjaren.shown()).await?;
    let total = match narrow.rekeningen {
        // The debiteuren are balance accounts, so their own saldi make the totals.
        Some(Rekeningen::Debiteuren) => {
            saldi.retain(report::AccountSaldo::receivable);
            json!({
                "debit": saldi.iter().try_fold(Cents::ZERO, |sum, saldo| sum.checked_add(saldo.cents.max(Cents::ZERO)))?,
                "credit": saldi.iter().try_fold(Cents::ZERO, |sum, saldo| sum.checked_add(saldo.cents.negated().max(Cents::ZERO)))?,
            })
        }
        None => {
            let totals = report::saldibalans_totals(boekjaren.shown()).await?;
            json!({ "debit": totals.debit, "credit": totals.credit })
        }
    };
    let (prior, previous) = previous_saldi(&boekjaren).await?;
    let rows: Vec<_> = saldi
        .iter()
        .map(|saldo| {
            json!({
                "id": saldo.account_id,
                "number": saldo.number,
                "name": account_name(locale, &saldo.name, &saldo.name_en),
                "kind": saldo.kind(),
                "debit": saldo.cents.max(Cents::ZERO),
                "credit": saldo.cents.negated().max(Cents::ZERO),
                "unappropriated": unappropriated(saldo, earlier, carrier),
                "previous": previous.get(&saldo.account_id),
            })
        })
        .collect();

    Ok(inertia::render(
        "Rapporten/Saldibalans",
        props! {
            boekjaren => boekjaren.props(),
            rows,
            total,
            filter => narrow.rekeningen,
            prior,
        },
    )
    .into_response())
}

/// Writes the saldibalans of `boekjaar` as a table to export.
///
/// # Errors
///
/// Returns the database's error and a `500` when the strings lack a key.
pub(crate) async fn table(boekjaar: &Boekjaar, locale: Locale) -> laravel::Result<Table> {
    let saldi = report::saldi(boekjaar, boekjaar).await?;
    let earlier = report::earlier_result(boekjaar).await?;
    let carrier = report::result_account(boekjaar).await?;
    let totals = report::saldibalans_totals(boekjaar).await?;
    let mut table =
        Table::new(locale, "saldibalans", boekjaar.label())?.columns(&["account", "kind", "debit", "credit"])?;
    for saldo in &saldi {
        let mut name = format!("{} {}", saldo.number, account_name(locale, &saldo.name, &saldo.name_en));
        if let Some(cents) = unappropriated(saldo, earlier, carrier) {
            name = format!(
                "{name} ({} {})",
                table.text("unappropriated")?,
                locale.money(Cents::new(cents)?)
            );
        }
        let row = vec![
            Cell::Text(name),
            Cell::Text(table.kind(saldo.kind())?),
            Cell::Cents(saldo.cents.max(Cents::ZERO)),
            Cell::Cents(saldo.cents.negated().max(Cents::ZERO)),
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

    Ok(table)
}

/// The result of earlier boekjaren that no resultaatbestemming has booked yet, credit positive, on
/// the account of the result of the boekjaar.
fn unappropriated(saldo: &report::AccountSaldo, earlier: i64, carrier: Option<AccountId>) -> Option<i64> {
    (earlier != 0 && Some(saldo.account_id) == carrier).then_some(-earlier)
}
