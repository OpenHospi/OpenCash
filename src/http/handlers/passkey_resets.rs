// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The reset of another user's passkeys or the handover of the account to a new person, and its
//! confirmation by a second bestuurslid when the user is a penningmeester.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::users;
use crate::models::{PasskeyReset, ResetError, User, UserId};

/// The new person's name when the reset hands the account over; without it the reset keeps the
/// person.
#[laravel::input]
#[validate(authenticated)]
pub struct Reset {
    #[validate(max_length(200).message("name"))]
    name: Option<String>,
}

/// Resets the passkeys of a user or hands the account over, or proposes either for a penningmeester.
pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Params(user): Params<UserId>,
    Valid(input): Valid<Reset>,
) -> laravel::Result<Redirect> {
    refused(PasskeyReset::start(&actor, user, input.name.as_deref()).await)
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
