// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Kostenplaatsen: the kostenplaatsen, their groups and subkostenplaatsen
//! (docs/ARCHITECTURE.md 4.5).

use std::collections::HashSet;

use laravel::auth::{Authenticated, Authorizable};
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::Sometimes;
use serde_json::{Value, json};

use crate::http::handlers::home;
use crate::http::handlers::language::Locale;
use crate::models::{
    Account, Kostenplaats, KostenplaatsId, Kostenplaatsgroep, LedgerPolicy, RolePolicy, Subkostenplaats,
    SubkostenplaatsId, User, Vereniging, today,
};

// NOTE: laravel-rust 0.4 validation.md, "Custom messages and labels": each message is a key of
// the frontend's `validation` messages, translated in the user's language.
#[laravel::input]
#[validate(authenticated)]
pub struct NewKostenplaats {
    #[validate(required.message("required"), max_length(100).message("nameLength"))]
    name: String,
    #[validate(
        required.message("required"),
        min_value(100).message("kostenplaatsNumber"),
        max_value(999).message("kostenplaatsNumber")
    )]
    number: i32,
}

#[laravel::input]
#[validate(authenticated)]
pub struct KostenplaatsChange {
    #[validate(required.message("required"), max_length(100).message("nameLength"))]
    name: Sometimes<String>,
    #[validate(
        min_value(100).message("kostenplaatsNumber"),
        max_value(999).message("kostenplaatsNumber")
    )]
    number: Sometimes<i32>,
    active: Sometimes<bool>,
    commissie: Sometimes<bool>,
}

/// Lists the kostenplaatsen with their own kas and bank accounts, the enabled ones they may take,
/// and, while the layer is on, their subkostenplaatsen.
pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let english = matches!(Locale::of(&request), Locale::En);
    let money: Vec<(Option<KostenplaatsId>, Value)> = Account::chart(vereniging, today()?)
        .await?
        .into_iter()
        .filter(|account| account.money && (account.enabled || account.kostenplaats_id.is_some()))
        .map(|account| {
            let row = json!({
                "id": account.id,
                "number": account.number,
                "name": if english { account.name_en } else { account.name },
                "kostenplaatsId": account.kostenplaats_id,
            });
            (account.kostenplaats_id, row)
        })
        .collect();
    let places = Kostenplaats::query()
        .filter(Kostenplaats::vereniging_id.eq(vereniging))
        .order_by(Kostenplaats::number)
        .get()
        .await?;
    let used: HashSet<KostenplaatsId> = db::query!(
        "SELECT DISTINCT kostenplaats_id FROM journal_lines
         WHERE vereniging_id = {vereniging} AND kostenplaats_id IS NOT NULL"
    )
    .select_as::<KostenplaatsId>()
    .await?
    .into_iter()
    .collect();
    let mut kostenplaatsen = Vec::with_capacity(places.len());
    for place in &places {
        kostenplaatsen.push(json!({
            "id": place.id,
            "number": format!("{:03}", place.number),
            "name": place.decrypt_name().await?,
            "fixed": place.standard,
            "active": place.active,
            "commissie": place.is_commissie,
            "used": used.contains(&place.id),
            "accounts": money
                .iter()
                .filter(|(linked, _)| *linked == Some(place.id))
                .map(|(_, account)| account)
                .collect::<Vec<_>>(),
        }));
    }
    let taken: Vec<i32> = places.iter().map(|place| place.number).collect();
    let mut names = Kostenplaatsgroep::names(vereniging).await?;
    let groups: Vec<Value> = (1..=9_i16)
        .map(|hundred| {
            let start = hundred * 100;
            json!({
                "from": start.to_string(),
                "name": names.remove(&start),
                "next": Kostenplaats::next_number(&taken, Some(start)).map(|number| format!("{number:03}")),
            })
        })
        .collect();
    let next = Kostenplaats::next_number(&taken, None).map(|number| format!("{number:03}"));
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
            groups,
            next,
            subkostenplaatsen => json!({
                "on": Vereniging::subkostenplaatsen(vereniging).await?,
                "list": list.into_iter().map(|(_, _, row)| row).collect::<Vec<_>>(),
            }),
            canBook => user.can(LedgerPolicy::book, ()).await?,
            canConfigure => user.can(LedgerPolicy::configure, ()).await?,
            moneyAccounts => money.into_iter().map(|(_, account)| account).collect::<Vec<_>>(),
        },
    ))
}

/// Adds a kostenplaats under the number the user chose.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewKostenplaats>,
) -> laravel::Result<Redirect> {
    Kostenplaats::add(&user, input.number, &input.name).await?;

    Ok(Redirect::back())
}

/// Renames, renumbers, switches on or off, or marks a kostenplaats as a commissie.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<KostenplaatsId>,
    Valid(input): Valid<KostenplaatsChange>,
) -> laravel::Result<Redirect> {
    let mut place = Kostenplaats::of(&user, id).await?;
    if let Some(name) = input.name.present() {
        place.rename(&user, name).await?;
    }
    if let Some(number) = input.number.present() {
        place.renumber(&user, *number).await?;
    }
    if let Some(active) = input.active.present() {
        place.set_active(&user, *active).await?;
    }
    if let Some(commissie) = input.commissie.present() {
        place.set_commissie(&user, *commissie).await?;
    }

    Ok(Redirect::back())
}

/// Removes a kostenplaats that nothing refers to.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<KostenplaatsId>,
) -> laravel::Result<Redirect> {
    Kostenplaats::of(&user, id).await?.remove(&user).await?;

    Ok(Redirect::back())
}
