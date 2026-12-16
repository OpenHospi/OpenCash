// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::ValidateSignature;
use laravel::prelude::*;

use crate::http::handlers::{
    account_passkeys, home, invitations, language, passkey_sign_in, passkeys, recovery_codes, sessions, sign_in,
    vereniging_sign_in, welcome,
};
use crate::http::middleware::throttle_sign_in;

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route.put("/language", language::update);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/sign-in", sign_in::show);
        route.post("/sign-in", sign_in::store).middleware(throttle_sign_in);
        route.get("/sign-in/passkey", passkey_sign_in::show);
        route
            .post("/sign-in/passkey", passkey_sign_in::store)
            .middleware(throttle_sign_in);
        route.get("/v/{slug}", vereniging_sign_in::show);
        route
            .get("/v/{slug}/invitations/{user}", invitations::show)
            .middleware(ValidateSignature);
        route.post("/passkeys", passkeys::store).middleware(throttle_sign_in);
    });

    route.middleware(Authenticate).group(|route| {
        route.get("/home", home::show);
        route.get("/recovery-codes", recovery_codes::show);
        route.get("/account/passkeys", account_passkeys::index);
        route
            .post("/account/passkeys", account_passkeys::store)
            .middleware(throttle_sign_in);
        route
            .delete("/account/passkeys/{passkey}", account_passkeys::destroy)
            .middleware(throttle_sign_in);
        route.delete("/sign-in", sign_in::destroy);
        route.delete("/sessions", sessions::destroy);
    });

    route.fallback(async || laravel::abort(404));
}
