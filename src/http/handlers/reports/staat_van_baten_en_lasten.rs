// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Staat van baten en lasten: the baten and the lasten of the boekjaar and their result.

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use super::{Boekjaren, ReportQuery, account_name};
use crate::http::handlers::home;
use crate::http::handlers::language::Locale;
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
) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let boekjaren = Boekjaren::of(user.vereniging_id, query.boekjaar).await?;
    let saldi = report::saldi(boekjaren.shown()).await?;
    let result = report::result(boekjaren.shown()).await?;
    let locale = Locale::of(&request);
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
    ))
}
