// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::container::Inject;
use laravel::inertia::Inertia;
use laravel::prelude::*;
use webauthn_rs::prelude::Webauthn;

use crate::http::handlers::{issuer_sign_in, passkey_sign_in};
use crate::models::Vereniging;

/// Shows the vereniging's own sign-in link: its issuer when it has one, otherwise the passkey prompt
/// for its accounts only.
// NOTE: ARCHITECTURE 4.4 (owner, 2026-12-15): the link goes straight to the vereniging's issuer.
pub async fn show(
    Params(slug): Params<String>,
    webauthn: Inject<Webauthn>,
    session: Session,
    inertia: Inertia,
) -> laravel::Result<Response> {
    let vereniging = Vereniging::by_slug(&slug).await?;
    if let Some(leave) = issuer_sign_in::leave(vereniging.id, &session, &inertia).await? {
        return Ok(leave.into_response());
    }

    Ok(passkey_sign_in::prompt(&webauthn, &session, Some(&vereniging))?.into_response())
}
