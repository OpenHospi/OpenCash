// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only AND MIT

use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::ValidateSignature;
use laravel::prelude::*;

use crate::http::handlers::{
    fixtures, home, invitations, language, passkey_sign_in, passkeys, recovery_codes, sessions, sign_in,
    vereniging_sign_in, welcome,
};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route.put("/language", language::update);
    route.get("/_fixtures/components", fixtures::components);
    route.get("/_fixtures/home", fixtures::home);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/sign-in", sign_in::show);
        route.post("/sign-in", sign_in::store);
        route.get("/sign-in/passkey", passkey_sign_in::show);
        route.post("/sign-in/passkey", passkey_sign_in::store);
        route.get("/v/{slug}", vereniging_sign_in::show);
        route
            .get("/v/{slug}/invitations/{user}", invitations::show)
            .middleware(ValidateSignature);
        route.post("/passkeys", passkeys::store);
    });

    route.middleware(Authenticate).group(|route| {
        route.get("/home", home::show);
        route.get("/recovery-codes", recovery_codes::show);
        route.delete("/sign-in", sign_in::destroy);
        route.delete("/sessions", sessions::destroy);
    });

    route.fallback(async || laravel::abort(404));
}
