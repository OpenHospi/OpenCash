// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::inertia::{HttpResponse, Inertia};
use laravel::prelude::*;

use crate::http::handlers::invitations::Link;
use crate::http::handlers::issuer_sign_in;
use crate::models::{Invitation, Invited, UserId, Vereniging};

/// Sends the browser of an open invitation to the vereniging's issuer, whose answer links the
/// issuer's account to the invited user and accepts the invitation.
///
/// The route checks the signature the invitation page gave and its expiry; a vereniging without an
/// issuer gets a `404`.
// NOTE: owner decision on #707 and #709 (2026-12-18): the invitation link leads to the issuer or to a
// passkey, and the issuer's account is linked on `iss` plus `sub`, whatever its e-mail address. A
// POST with the session's CSRF token, so another site cannot link its own account to a visitor's
// invitation (ASVS 5.0 3.5.1).
pub async fn store(
    Params((slug, user)): Params<(String, UserId)>,
    Query(link): Query<Link>,
    session: Session,
    inertia: Inertia,
) -> laravel::Result<HttpResponse> {
    let vereniging = Vereniging::by_slug(&slug).await?;
    vereniging
        .id
        .scope(async || {
            let invitation = Invitation::open(user, link.invitation).await?;
            let invited = Invited {
                user,
                invitation: invitation.id,
            };
            issuer_sign_in::accept(vereniging.id, invited, &session, &inertia)
                .await?
                .or_abort(404)
        })
        .await
}
