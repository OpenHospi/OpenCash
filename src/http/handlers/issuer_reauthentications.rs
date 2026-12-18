// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::prelude::*;

use crate::http::handlers::issuer_sign_in;
use crate::models::User;

/// Sends a user who signs in through the vereniging's issuer there to sign in again, so they may add
/// a first passkey; a user without an issuer identity gets a `404`.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    inertia: Inertia,
) -> laravel::Result<HttpResponse> {
    issuer_sign_in::reauthenticate(&user, &session, &inertia)
        .await?
        .or_abort(404)
}
