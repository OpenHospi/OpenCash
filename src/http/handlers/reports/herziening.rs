// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The herziening of the btw on fixed assets in a boekjaar, as figures for the last aangifte of the
//! boekjaar. OpenCash reports them and never files them.

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::home;
use crate::models::{Asset, BoekjaarId, Boekjaren, BtwStatus, LedgerPolicy, User};

/// Picks the boekjaar and its definitive deduction ratio in whole percent.
#[laravel::query]
pub struct HerzieningQuery {
    boekjaar: Option<BoekjaarId>,
    percentage: Option<i64>,
}

/// Shows the herziening of every asset with voorbelasting in its term, for a vereniging that is or
/// was btw-plichtig.
// NOTE: Uitvoeringsbeschikking OB 1968 art. 13 lid 2 and 3: the herziening goes into the aangifte
// over the last tijdvak of the boekjaar, on the figures of the whole boekjaar.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<HerzieningQuery>,
) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    BtwStatus::plichtig_since(vereniging).await?.or_abort(404)?;
    let boekjaren = Boekjaren::of(vereniging, query.boekjaar).await?;
    let percentage = query.percentage.filter(|percent| (0..=100).contains(percent));
    let (rule, rows) = Asset::herziening(vereniging, boekjaren.shown(), percentage).await?;
    let mut shown: Vec<Value> = Vec::with_capacity(rows.len());
    for row in rows {
        let asset = Asset::query()
            .filter(Asset::vereniging_id.eq(vereniging) & Asset::id.eq(row.asset))
            .first_or_fail()
            .await?;
        shown.push(json!({
            "id": row.asset,
            "name": asset.decrypt_name().await?,
            "kind": row.kind,
            "year": row.year,
            "term": row.term,
            "levering": row.levering,
            "btw": asset.btw,
            "share": row.figures.map(|figures| figures.share),
            "deducted": row.figures.map(|figures| figures.deducted),
            "allowed": row.figures.map(|figures| figures.allowed),
            "herziening": row.figures.map(|figures| figures.herziening),
        }));
    }

    Ok(inertia::render(
        "Rapporten/Herziening",
        props! {
            shell => home::shell(&user).await?,
            boekjaren => boekjaren.props(),
            percentage,
            source => rule.map(|rule| rule.source),
            rows => shown,
        },
    ))
}
