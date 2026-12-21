// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's test sign-in through the issuer just connected, which links their own
//! account and confirms the issuer.

use laravel::auth::{Authenticated, Authorizable};
use laravel::container::Inject;
use laravel::http::RequestId;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::prelude::*;
use webauthn_rs::prelude::Webauthn;

use crate::http::handlers::{account_passkeys, issuer_sign_in};
use crate::models::{IntegrationPolicy, User};

/// Sends the penningmeester to the issuer: to sign in again when their account is linked, else to
/// link it after a fresh sign-in with a passkey; the answer comes back to the settings.
///
/// The body holds `confirmation`, the answer to the sign-in challenge of the settings page, when the
/// account is not linked yet.
// NOTE: ASVS 5.0 7.5.1: a new way to sign in asks a full re-authentication first (decision on #480).
pub async fn store(
    webauthn: Inject<Webauthn>,
    Authenticated(user): Authenticated<User>,
    session: Session,
    inertia: Inertia,
    request_id: RequestId,
    request: Request,
) -> laravel::Result<HttpResponse> {
    user.authorize(IntegrationPolicy::connect, ()).await?;
    if user.issuer_subject_index.is_some() {
        return issuer_sign_in::reauthenticate(&user, true, false, false, &session, &inertia)
            .await?
            .or_abort(404);
    }
    account_passkeys::confirmed(&webauthn, &user, &session, &request_id, &request).await?;

    issuer_sign_in::link(&user, true, &session, &inertia)
        .await?
        .or_abort(404)
}
