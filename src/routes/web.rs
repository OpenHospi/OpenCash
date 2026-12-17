// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::ValidateSignature;
use laravel::prelude::*;

use crate::http::handlers::{
    booking_rights, btw_statuses, fiscal_status, home, invitations, language, passkey_sign_in, passkeys,
    penningmeester_proposals, penningmeesters, recovery_codes, roles, sessions, sign_in, users, vereniging_sign_in,
    welcome,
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
        route.get("/settings/users", users::index);
        route.put("/settings/users/{user}/role", roles::update);
        route.delete("/settings/users/{user}/role", roles::destroy);
        route.put("/settings/users/{user}/booking-right", booking_rights::update);
        route.post(
            "/settings/users/{user}/penningmeester-proposal",
            penningmeester_proposals::store,
        );
        route.post("/settings/users/{user}/penningmeester", penningmeesters::store);
        route.get("/settings/btw", fiscal_status::show);
        route.put("/settings/btw", fiscal_status::update);
        route.post("/settings/btw/status", btw_statuses::store);
    });

    route.fallback(async || laravel::abort(404));
}
