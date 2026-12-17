// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Saldibalans: the saldo of every account at the end of the boekjaar, on the debit or the
//! credit side, with the totals of both sides.

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use super::{Boekjaren, ReportQuery, account_name};
use crate::http::handlers::home;
use crate::http::handlers::language::Locale;
use crate::models::report;
use crate::models::{LedgerPolicy, User};

/// Shows the saldibalans of the boekjaar. The result of earlier boekjaren that no
/// resultaatbestemming has booked yet is a row of its own, so both sides add up to the same.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<ReportQuery>,
    request: Request,
) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let boekjaren = Boekjaren::of(user.vereniging_id, query.boekjaar).await?;
    let saldi = report::saldi(boekjaren.shown()).await?;
    let earlier = report::earlier_result(boekjaren.shown()).await?;
    let totals = report::saldibalans_totals(boekjaren.shown()).await?;
    let locale = Locale::of(&request);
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
            })
        })
        .collect();

    Ok(inertia::render(
        "Rapporten/Saldibalans",
        props! {
            shell => home::shell(&user).await?,
            boekjaren => boekjaren.props(),
            rows,
            earlierResult => (earlier != 0).then(|| json!({ "debit": earlier.max(0), "credit": (-earlier).max(0) })),
            total => json!({ "debit": totals.debit, "credit": totals.credit }),
        },
    ))
}
