// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Begroting: the begrote baten and lasten per kostenplaats and Onvoorzien,
//! and the planned toevoeging and onttrekking per reserve, per version of the begroting of a
//! boekjaar (docs/ARCHITECTURE.md 4.5).

use std::collections::HashMap;

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use opencash_money::Amount;
use serde_json::json;

use crate::http::handlers::home;
use crate::http::handlers::language::Locale;
use crate::http::handlers::reports::account_name;
use crate::models::{
    AccountId, Begroting, BegrotingId, BoekjaarId, Boekjaren, Kostenplaats, KostenplaatsId, LedgerPolicy, RolePolicy,
    User, Vereniging,
};

/// Picks the boekjaar and the version the page shows; without one, the latest version.
#[laravel::query]
pub struct BegrotingQuery {
    boekjaar: Option<BoekjaarId>,
    versie: Option<BegrotingId>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewVersion {
    boekjaar: BoekjaarId,
    #[validate(required.message("required"), max_length(100).message("nameLength"))]
    name: String,
    adopted_on: Option<Date>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct VersionChange {
    /// The begrote baten per kostenplaats id, in cents.
    #[validate(each(min_value(0).message("budgetAmount")))]
    baten: HashMap<String, i64>,
    /// The begrote lasten per kostenplaats id, in cents.
    #[validate(each(min_value(0).message("budgetAmount")))]
    lasten: HashMap<String, i64>,
    #[validate(min_value(0).message("budgetAmount"))]
    onvoorzien: i64,
    /// The planned toevoeging per reserve account id, in cents.
    #[serde(default)]
    #[validate(each(min_value(0).message("budgetAmount")))]
    toevoegingen: HashMap<String, i64>,
    /// The planned onttrekking per reserve account id, in cents.
    #[serde(default)]
    #[validate(each(min_value(0).message("budgetAmount")))]
    onttrekkingen: HashMap<String, i64>,
}

/// Shows one version of the begroting of a boekjaar, with every kostenplaats and its saldo.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<BegrotingQuery>,
    request: Request,
) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let boekjaren = Boekjaren::of(vereniging, query.boekjaar).await?;
    let versions = Begroting::versions(boekjaren.shown()).await?;
    let shown = match query.versie {
        Some(id) => Some(versions.iter().find(|version| version.id == id).or_abort(404)?),
        None => versions.last(),
    };
    let lines = match shown {
        Some(version) => version.lines().await?,
        None => HashMap::new(),
    };
    let places = Kostenplaats::query()
        .filter(Kostenplaats::vereniging_id.eq(vereniging))
        .order_by(Kostenplaats::number)
        .get()
        .await?;
    let mut kostenplaatsen = Vec::with_capacity(places.len());
    for place in &places {
        let (baten, lasten) = lines.get(&place.id).map_or((0, 0), |line| (line.baten, line.lasten));
        kostenplaatsen.push(json!({
            "id": place.id,
            "number": format!("{:03}", place.number),
            "name": place.decrypt_name().await?,
            "active": place.active,
            "baten": baten,
            "lasten": lasten,
            "saldo": baten.checked_sub(lasten).or_abort(500)?,
        }));
    }
    let planned = match shown {
        Some(version) => version.reserve_lines().await?,
        None => HashMap::new(),
    };
    let accounts = Begroting::reserve_accounts(vereniging).await?;
    let mut reserves = Vec::with_capacity(accounts.len());
    for account in &accounts {
        let line = planned.get(&account.id);
        if !account.enabled && line.is_none() {
            continue;
        }
        let (name, name_en) = account.names().await?;
        reserves.push(json!({
            "id": account.id,
            "number": account.number,
            "name": account_name(Locale::of(&request), &name, &name_en),
            "toevoeging": line.map_or(0, |line| line.toevoeging),
            "onttrekking": line.map_or(0, |line| line.onttrekking),
        }));
    }
    let mut listed = Vec::with_capacity(versions.len());
    for version in &versions {
        listed.push(json!({
            "id": version.id,
            "name": version.decrypt_name().await?,
            "adoptedOn": version.adopted_on,
        }));
    }
    let can_configure = user.can(LedgerPolicy::configure, ()).await?;

    Ok(inertia::render(
        "Settings/Begroting",
        props! {
            shell => home::shell(&user).await?,
            canViewUsers => user.can(RolePolicy::view, ()).await?,
            boekjaren => boekjaren.props(),
            versions => listed,
            shown => shown.map(|version| version.id),
            kostenplaatsen,
            reserves,
            onvoorzien => shown.map_or(0, |version| version.onvoorzien),
            canConfigure => can_configure,
            warningPercent => Vereniging::budget_warning_percent(vereniging).await?,
            bufferFloor => Vereniging::buffer_floor(vereniging).await?,
            // A version the ALV adopted never changes; a change is a herbegroting.
            editable => can_configure && shown.is_some_and(|version| version.adopted_on.is_none()),
            // NOTE: docs/ARCHITECTURE.md 4.5: a herbegroting follows once the ALV adopted the version before.
            canAdd => can_configure && versions.last().is_none_or(|version| version.adopted_on.is_some()),
        },
    ))
}

/// Starts a version of the begroting: the first, or a herbegroting as a copy of the one before.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewVersion>,
) -> laravel::Result<Redirect> {
    let added = Begroting::add(&user, input.boekjaar, &input.name, input.adopted_on).await?;

    Ok(Redirect::to(format!(
        "/settings/begroting?boekjaar={}&versie={}",
        input.boekjaar, added.id
    )))
}

/// Sets the begrote amounts of a voorlopig version.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<BegrotingId>,
    Valid(input): Valid<VersionChange>,
) -> laravel::Result<Redirect> {
    let mut version = Begroting::of(&user, id).await?;
    let mut lines = HashMap::new();
    for (key, &baten) in &input.baten {
        let (Ok(kostenplaats), Some(&lasten)) = (key.parse::<KostenplaatsId>(), input.lasten.get(key)) else {
            invalid!(kostenplaatsen => "kostenplaatsUnknown");
        };
        lines.insert(kostenplaats, (amount(baten)?, amount(lasten)?));
    }
    if lines.len() != input.lasten.len() {
        invalid!(kostenplaatsen => "kostenplaatsUnknown");
    }
    let mut reserves = HashMap::new();
    for (key, &toevoeging) in &input.toevoegingen {
        let (Ok(account), Some(&onttrekking)) = (key.parse::<AccountId>(), input.onttrekkingen.get(key)) else {
            invalid!(reserves => "reserveUnknown");
        };
        reserves.insert(account, (amount(toevoeging)?, amount(onttrekking)?));
    }
    if reserves.len() != input.onttrekkingen.len() {
        invalid!(reserves => "reserveUnknown");
    }
    version.set(&user, &lines, &reserves, amount(input.onvoorzien)?).await?;

    Ok(Redirect::back())
}

/// Reads validated cents as an amount; validation already refused a negative one.
fn amount(cents: i64) -> laravel::Result<Amount> {
    Amount::new(cents).ok().or_abort(422)
}

#[laravel::input]
#[validate(authenticated)]
pub struct Adoption {
    #[validate(required.message("required"))]
    adopted_on: Date,
}

/// Records the day the ALV adopted a version, after which it never changes.
pub async fn adopt(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<BegrotingId>,
    Valid(input): Valid<Adoption>,
) -> laravel::Result<Redirect> {
    Begroting::of(&user, id).await?.adopt(&user, input.adopted_on).await?;

    Ok(Redirect::back())
}
