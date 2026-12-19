// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Signing in and recovering an account.

use laravel::prelude::*;

use crate::http::handlers::{
    account_recovery, account_recovery_code, account_recovery_passkey, passkey_sign_in, passkeys, sign_in,
    sign_in_methods, sign_in_verenigingen,
};
use crate::http::middleware::throttle_sign_in;

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/sign-in", sign_in::show);
    route.post("/sign-in", sign_in::store).middleware(throttle_sign_in);
    route.get("/sign-in/methods", sign_in_methods::show);
    route
        .get("/sign-in/verenigingen", sign_in_verenigingen::index)
        .middleware(throttle_sign_in);
    route
        .post("/sign-in/verenigingen", sign_in_verenigingen::store)
        .middleware(throttle_sign_in);
    route.get("/sign-in/passkey", passkey_sign_in::show);
    route
        .post("/sign-in/passkey", passkey_sign_in::store)
        .middleware(throttle_sign_in);
    route.get("/recovery", account_recovery::show);
    route
        .post("/recovery", account_recovery::store)
        .middleware(throttle_sign_in);
    route.get("/recovery/code", account_recovery_code::show);
    route
        .post("/recovery/code", account_recovery_code::store)
        .middleware(throttle_sign_in);
    route.get("/recovery/passkey", account_recovery_passkey::show);
    route
        .post("/recovery/passkey", account_recovery_passkey::store)
        .middleware(throttle_sign_in);
    route.post("/passkeys", passkeys::store).middleware(throttle_sign_in);
}
