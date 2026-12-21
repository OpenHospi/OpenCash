// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The consent page where a user lets an MCP client act for them.

use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::oauth_authorizations;

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    // NOTE: ASVS 5.0 2.4.1: the page and the answer each fetch the client's metadata document when it
    // is not cached, so both count in one bucket.
    route
        .get("/oauth/authorize", oauth_authorizations::show)
        .middleware(Throttle::per_minute(20).bucket("oauth-authorize"));
    route
        .post("/oauth/authorize", oauth_authorizations::store)
        .middleware(Throttle::per_minute(20).bucket("oauth-authorize"));
}
