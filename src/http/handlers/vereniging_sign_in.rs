// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::http::handlers::issuer_sign_in;
use crate::models::Vereniging;

/// Sends a sign-in link to the vereniging's issuer; a vereniging without one has no such link.
// NOTE: owner, 2026-12-18 (#707): the link is a redirect, no page; #709 replaces it with the
// invitation's own way to the issuer.
pub async fn show(Params(slug): Params<String>, session: Session, inertia: Inertia) -> laravel::Result<Response> {
    let vereniging = Vereniging::by_slug(&slug).await?;
    let leave = issuer_sign_in::leave(vereniging.id, &session, &inertia)
        .await?
        .or_abort(404)?;

    Ok(leave.into_response())
}
