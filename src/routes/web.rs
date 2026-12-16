// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::ValidateSignature;
use laravel::prelude::*;

use crate::http::handlers::{
    home, invitations, kostenplaatsen, language, passkey_sign_in, passkeys, recovery_codes, sessions, sign_in,
    subkostenplaatsen, subkostenplaatsen_layer, vereniging_sign_in, welcome,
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
        route.delete("/sign-in", sign_in::destroy);
        route.delete("/sessions", sessions::destroy);
        route.get("/instellingen/kostenplaatsen", kostenplaatsen::index);
        route.put("/instellingen/subkostenplaatsen", subkostenplaatsen_layer::update);
        route.post("/subkostenplaatsen", subkostenplaatsen::store);
        route.patch("/subkostenplaatsen/{subkostenplaats}", subkostenplaatsen::update);
        route.delete("/subkostenplaatsen/{subkostenplaats}", subkostenplaatsen::destroy);
    });

    route.fallback(async || laravel::abort(404));
}
