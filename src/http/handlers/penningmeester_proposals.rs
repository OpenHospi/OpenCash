// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A bestuurslid's proposal of a new penningmeester, which a second bestuurslid confirms.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::http::handlers::users;
use crate::models::{Role, User, UserId};

/// Proposes a bestuurslid or an aspirant-penningmeester as penningmeester.
pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Params(user): Params<UserId>,
) -> laravel::Result<Redirect> {
    Role::propose_penningmeester(&actor, user).await?;

    Ok(redirect!(users::index))
}
