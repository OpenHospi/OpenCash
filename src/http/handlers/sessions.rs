// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::{Auth, Authenticated};
use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::http::handlers::sign_in;
use crate::models::User;

/// Ends every session of the user, this one too.
// NOTE: ASVS 5.0 7.4.1: `scope_to_vereniging` refuses any session signed in before this moment.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    auth: Auth<User>,
    inertia: Inertia,
) -> laravel::Result<Redirect> {
    User::end_sessions(&user, user.id).await?;
    auth.logout().await?;
    inertia.clear_history();

    Ok(redirect!(sign_in::show))
}
