// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Pages reached from a link outside OpenCash: the return from an issuer and a signed invitation.

use laravel::http::middleware::ValidateSignature;
use laravel::prelude::*;

use crate::http::handlers::{invitation_issuer, invitations, issuer_sign_in};
use crate::http::middleware::throttle_sign_in;

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    // A signed-in user comes back here from a re-authentication at the issuer.
    route.get("/sign-in/issuer/callback", issuer_sign_in::show);

    // An account with a passkey may be signed in when it opens its invitation.
    route
        .get("/invitations/{user}", invitations::show)
        .middleware(ValidateSignature);
    route
        .post("/invitations/{user}", invitations::update)
        .middleware(ValidateSignature)
        .middleware(throttle_sign_in);
    route
        .post("/invitations/{user}/issuer", invitation_issuer::store)
        .middleware(ValidateSignature)
        .middleware(throttle_sign_in);
}
