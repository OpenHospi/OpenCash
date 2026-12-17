// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's switch for the requirement of a passkey that cannot be backed up.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{User, Vereniging};

#[laravel::input]
#[validate(authenticated)]
pub struct Requirement {
    on: bool,
}

/// Switches the requirement for every role of the vereniging on or off.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<Requirement>,
) -> laravel::Result<Redirect> {
    Vereniging::require_hardware_key(&user, input.on).await?;

    Ok(Redirect::back())
}
