// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authenticated;
use laravel::container::Inject;
use laravel::http::RequestId;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::prelude::*;
use webauthn_rs::prelude::Webauthn;

use crate::http::handlers::{account_passkeys, issuer_sign_in};
use crate::models::User;

/// Sends a user who signs in with a passkey to sign in afresh at the vereniging's issuer, after a
/// fresh sign-in with a passkey, so the issuer's answer links its account to theirs; a user with an
/// issuer account, or in a vereniging without an issuer, gets a `404`.
///
/// The body holds `confirmation`, the answer to the sign-in challenge of the passkeys page.
// NOTE: ASVS 5.0 7.5.1: a new way to sign in asks a full re-authentication first (decision on #480).
pub async fn store(
    webauthn: Inject<Webauthn>,
    Authenticated(user): Authenticated<User>,
    session: Session,
    inertia: Inertia,
    request_id: RequestId,
    request: Request,
) -> laravel::Result<HttpResponse> {
    account_passkeys::confirmed(&webauthn, &user, &session, &request_id, &request).await?;

    issuer_sign_in::link(&user, false, &session, &inertia)
        .await?
        .or_abort(404)
}
