// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The fresh passkey sign-in before a new passkey, given with a click of its own.

use laravel::auth::Authenticated;
use laravel::container::Inject;
use laravel::http::RequestId;
use laravel::prelude::*;
use webauthn_rs::prelude::Webauthn;

use crate::http::handlers::account_passkeys::{self, Confirmed, confirmed};
use crate::models::User;

/// Checks the fresh sign-in in the body's `confirmation` and lets the page add one passkey within
/// the challenge lifetime.
pub async fn store(
    webauthn: Inject<Webauthn>,
    Authenticated(user): Authenticated<User>,
    session: Session,
    request_id: RequestId,
    request: Request,
) -> laravel::Result<Redirect> {
    confirmed(&webauthn, &user, &session, &request_id, &request).await?;
    Confirmed::put(&session, user.id);

    Ok(redirect!(account_passkeys::index))
}
