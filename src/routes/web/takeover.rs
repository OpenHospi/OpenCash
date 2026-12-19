// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A new bestuur asking to take over an administration.

use laravel::http::middleware::{LimitUploads, Throttle};
use laravel::prelude::*;

use crate::http::handlers::takeover;
use crate::http::middleware::throttle_sign_in;

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/overname", takeover::applicant::show);
    route
        .post("/overname", takeover::applicant::store)
        .middleware(throttle_sign_in);
    route.get("/overname/code", takeover::code::show);
    route
        .post("/overname/code", takeover::code::store)
        .middleware(throttle_sign_in);
    route
        .put("/overname/code", takeover::code::update)
        .middleware(throttle_sign_in);
    route.get("/overname/uittreksel", takeover::extract::show);
    // One extract of at most 5 MB, with room for the form around it, three a minute per IP address.
    // NOTE: OWASP ASVS 5.0 2.4.1: each check reads a PDF and may fetch CRLs.
    route
        .post("/overname/uittreksel", takeover::extract::store)
        .middleware(throttle_sign_in)
        .middleware(LimitUploads::megabytes(6))
        .middleware(Throttle::per_minute(3).bucket("kvk-extract"));
    route.get("/overname/verstuurd", takeover::show);
}
