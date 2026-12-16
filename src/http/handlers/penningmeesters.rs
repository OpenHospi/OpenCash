// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The appointment of a penningmeester, confirmed by a second bestuurslid.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::http::handlers::users;
use crate::models::{Role, User, UserId};

/// Confirms another bestuurslid's proposal, which makes the user penningmeester.
pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Params(user): Params<UserId>,
) -> laravel::Result<Redirect> {
    Role::confirm_penningmeester(&actor, user).await?;

    Ok(redirect!(users::index))
}
