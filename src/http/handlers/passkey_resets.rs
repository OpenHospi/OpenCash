// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The reset of another user's passkeys, and its confirmation by a second bestuurslid when the user
//! is a penningmeester.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::users;
use crate::models::{PasskeyReset, ResetError, User, UserId};

/// Resets the passkeys of a user, or proposes the reset of a penningmeester's.
pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Params(user): Params<UserId>,
) -> laravel::Result<Redirect> {
    refused(PasskeyReset::start(&actor, user).await)
}

/// Confirms another bestuurslid's proposal to reset a penningmeester's passkeys.
pub async fn update(
    Authenticated(actor): Authenticated<User>,
    Params(user): Params<UserId>,
) -> laravel::Result<Redirect> {
    refused(PasskeyReset::confirm(&actor, user).await)
}

/// Withdraws the actor's own proposal to reset a penningmeester's passkeys.
pub async fn destroy(
    Authenticated(actor): Authenticated<User>,
    Params(user): Params<UserId>,
) -> laravel::Result<Redirect> {
    refused(PasskeyReset::withdraw(&actor, user).await)
}

/// Shows a refused reset on the page.
fn refused(reset: laravel::Result<PasskeyReset>) -> laravel::Result<Redirect> {
    match reset {
        Ok(_) => Ok(redirect!(users::index)),
        Err(error) => match error.downcast_ref::<ResetError>() {
            Some(ResetError::Own) => invalid!(role => "ownReset"),
            Some(ResetError::NoPasskey) => invalid!(role => "noPasskey"),
            Some(ResetError::Expired) => invalid!(role => "resetExpired"),
            None => Err(error),
        },
    }
}
