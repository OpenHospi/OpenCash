// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The consent page where a user lets an MCP client act for them.

use laravel::prelude::*;

use crate::http::handlers::oauth_authorizations;

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/oauth/authorize", oauth_authorizations::show);
    route.post("/oauth/authorize", oauth_authorizations::store);
}
