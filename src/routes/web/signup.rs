// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Signing up a vereniging.

use laravel::prelude::*;

use crate::http::handlers::signup;
use crate::http::middleware::{signups_open, throttle_sign_in};

/// Registers the routes of this area, which answer only while signups are open.
pub fn routes(route: &mut Router) {
    route.middleware(signups_open).group(steps);
}

fn steps(route: &mut Router) {
    route.get("/aanmelden", signup::kvk::show);
    route
        .post("/aanmelden", signup::kvk::store)
        .middleware(throttle_sign_in);
    route
        .post("/aanmelden/zonder-kvk", signup::without_kvk::store)
        .middleware(throttle_sign_in);
    route.get("/aanmelden/in-gebruik", signup::in_use::show);
    route.get("/aanmelden/vereniging", signup::vereniging::show);
    route.post("/aanmelden/vereniging", signup::vereniging::store);
    route.get("/aanmelden/account", signup::account::show);
    route
        .post("/aanmelden/account", signup::account::store)
        .middleware(throttle_sign_in);
    route.get("/aanmelden/code", signup::code::show);
    route
        .post("/aanmelden/code", signup::code::store)
        .middleware(throttle_sign_in);
    route
        .put("/aanmelden/code", signup::code::update)
        .middleware(throttle_sign_in);
    route.get("/aanmelden/passkey", signup::passkey::show);
    route
        .post("/aanmelden/passkey", signup::passkey::store)
        .middleware(throttle_sign_in);
}
