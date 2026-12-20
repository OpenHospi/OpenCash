// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::prelude::*;

use crate::http::handlers::{account_handovers, issuer_sign_in};
use crate::models::User;

/// What the re-authentication is for: a first passkey, or the handover of the account.
#[laravel::input]
#[validate(authenticated)]
pub struct Purpose {
    handover: Option<bool>,
}

/// Sends a user who signs in through the vereniging's issuer there to sign in again, so they may add
/// a first passkey or hand the account over; a user without an issuer identity gets a `404`.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    inertia: Inertia,
    Valid(purpose): Valid<Purpose>,
) -> laravel::Result<HttpResponse> {
    if purpose.handover == Some(true) {
        session.put(account_handovers::ASKED, true);
    } else {
        session.forget(account_handovers::ASKED);
    }
    issuer_sign_in::reauthenticate(&user, false, &session, &inertia)
        .await?
        .or_abort(404)
}
