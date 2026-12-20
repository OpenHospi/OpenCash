// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::prelude::*;

use crate::http::handlers::{account_handovers, email_changes, issuer_sign_in};
use crate::models::User;

/// What the re-authentication is for: a first passkey, the handover of the account, or a new
/// e-mail address.
#[laravel::input]
#[validate(authenticated)]
pub struct Purpose {
    handover: Option<bool>,
    email: Option<bool>,
}

/// Sends a user who signs in through the vereniging's issuer there to sign in again, so they may add
/// a first passkey, hand the account over or give a new e-mail address; a user without an issuer identity gets a `404`.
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
    if purpose.email == Some(true) {
        session.put(email_changes::ASKED, true);
    } else {
        session.forget(email_changes::ASKED);
    }
    issuer_sign_in::reauthenticate(&user, false, &session, &inertia)
        .await?
        .or_abort(404)
}
