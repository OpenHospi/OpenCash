// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The switch of a proven domain: "Iedereen met een @domein-account mag declaraties indienen".

use laravel::auth::{Authenticated, Authorizable};
use laravel::prelude::*;

use crate::http::handlers::sign_in_settings;
use crate::models::{IntegrationPolicy, SignInDomain, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Members {
    sign_in: bool,
}

/// Switches whether everyone the issuer vouches for at the domain signs in without an invitation.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(domain): Params<i64>,
    Valid(input): Valid<Members>,
) -> laravel::Result<Redirect> {
    user.authorize(IntegrationPolicy::connect, ()).await?;
    SignInDomain::set_members(&user, domain, input.sign_in).await?;

    Ok(redirect!(sign_in_settings::index))
}
