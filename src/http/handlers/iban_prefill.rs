// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's switch for the IBAN prefill from a Congressus issuer.

use laravel::auth::{Authenticated, Authorizable};
use laravel::prelude::*;

use crate::models::{IntegrationPolicy, Issuer, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Prefill {
    on: bool,
}

/// Switches the IBAN prefill on or off; the next sign-in asks Congressus's `bank` scope, or not.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<Prefill>,
) -> laravel::Result<Redirect> {
    user.authorize(IntegrationPolicy::connect, ()).await?;
    Issuer::prefill(&user, input.on).await?;

    Ok(Redirect::back())
}
