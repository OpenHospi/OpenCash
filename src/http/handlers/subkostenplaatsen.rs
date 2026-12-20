// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Adds, changes and removes subkostenplaatsen (docs/ARCHITECTURE.md 4.5).

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::Sometimes;

use crate::models::{KostenplaatsId, Subkostenplaats, SubkostenplaatsId, User};

// NOTE: laravel-rust 0.4 validation.md, "Custom messages and labels": each message is a key of
// the frontend's `validation` messages, translated in the user's language.
#[laravel::input]
#[derive(rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[validate(authenticated)]
pub struct NewSubkostenplaats {
    #[validate(required.message("required"))]
    pub kostenplaats_id: KostenplaatsId,
    #[validate(required.message("required"), max_length(100).message("nameLength"))]
    pub name: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SubkostenplaatsChange {
    #[validate(required.message("required"), max_length(100).message("nameLength"))]
    name: Sometimes<String>,
    #[validate(
        min_value(1).message("subkostenplaatsNumber"),
        max_value(99).message("subkostenplaatsNumber")
    )]
    number: Sometimes<i16>,
    active: Sometimes<bool>,
}

/// Adds a subkostenplaats under a kostenplaats, with the next free number there.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewSubkostenplaats>,
) -> laravel::Result<Redirect> {
    Subkostenplaats::add(&user, input.kostenplaats_id, &input.name).await?;

    Ok(Redirect::back())
}

/// Renames, renumbers or switches a subkostenplaats on or off.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<SubkostenplaatsId>,
    Valid(input): Valid<SubkostenplaatsChange>,
) -> laravel::Result<Redirect> {
    let mut sub = Subkostenplaats::of(&user, id).await?;
    if let Some(name) = input.name.present() {
        sub.rename(&user, name).await?;
    }
    if let Some(number) = input.number.present() {
        sub.renumber(&user, *number).await?;
    }
    if let Some(active) = input.active.present() {
        sub.set_active(&user, *active).await?;
    }

    Ok(Redirect::back())
}

/// Removes a subkostenplaats that no booking line carries.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<SubkostenplaatsId>,
) -> laravel::Result<Redirect> {
    Subkostenplaats::of(&user, id).await?.remove(&user).await?;

    Ok(Redirect::back())
}
