// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's switch for the layer of subkostenplaatsen.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{User, Vereniging};

#[laravel::input]
#[validate(authenticated)]
pub struct Layer {
    on: bool,
}

/// Turns the subkostenplaatsen on or off for the vereniging.
pub async fn update(Authenticated(user): Authenticated<User>, Valid(input): Valid<Layer>) -> laravel::Result<Redirect> {
    Vereniging::set_subkostenplaatsen(&user, input.on).await?;

    Ok(Redirect::back())
}
