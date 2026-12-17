// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Kostenplaatsen, with the subkostenplaatsen.

use std::collections::HashSet;

use laravel::auth::{Authenticated, Authorizable};
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::home;
use crate::models::{Kostenplaats, LedgerPolicy, RolePolicy, Subkostenplaats, SubkostenplaatsId, User, Vereniging};

/// Lists the kostenplaatsen and, while the layer is on, their subkostenplaatsen.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let places = Kostenplaats::query()
        .filter(Kostenplaats::vereniging_id.eq(vereniging))
        .order_by(Kostenplaats::number)
        .get()
        .await?;
    let mut kostenplaatsen = Vec::with_capacity(places.len());
    for place in &places {
        kostenplaatsen.push(json!({
            "id": place.id,
            "number": format!("{:03}", place.number),
            "name": place.decrypt_name().await?,
            "fixed": place.standard,
            "active": place.active,
            "commissie": place.is_commissie,
        }));
    }
    let used: HashSet<SubkostenplaatsId> = db::query!(
        "SELECT DISTINCT subkostenplaats_id FROM journal_lines
         WHERE vereniging_id = {vereniging} AND subkostenplaats_id IS NOT NULL"
    )
    .select_as::<SubkostenplaatsId>()
    .await?
    .into_iter()
    .collect();
    let subs = Subkostenplaats::query()
        .filter(Subkostenplaats::vereniging_id.eq(vereniging))
        .order_by(Subkostenplaats::number)
        .get()
        .await?;
    let mut list: Vec<(i32, i16, Value)> = Vec::with_capacity(subs.len());
    for sub in &subs {
        let place = places
            .iter()
            .find(|place| place.id == sub.kostenplaats_id)
            .or_abort(500)?;
        list.push((
            place.number,
            sub.number,
            json!({
                "id": sub.id,
                "kostenplaatsId": place.id,
                "kostenplaats": format!("{:03}", place.number),
                "number": format!("{:02}", sub.number),
                "name": sub.decrypt_name().await?,
                "active": sub.active,
                "used": used.contains(&sub.id),
            }),
        ));
    }
    list.sort_by_key(|(place, number, _)| (*place, *number));

    Ok(inertia::render(
        "Settings/Kostenplaatsen",
        props! {
            shell => home::shell(&user).await?,
            canViewUsers => user.can(RolePolicy::view, ()).await?,
            kostenplaatsen,
            subkostenplaatsen => json!({
                "on": Vereniging::subkostenplaatsen(vereniging).await?,
                "list": list.into_iter().map(|(_, _, row)| row).collect::<Vec<_>>(),
            }),
            canBook => user.can(LedgerPolicy::book, ()).await?,
            canConfigure => user.can(LedgerPolicy::configure, ()).await?,
        },
    ))
}
