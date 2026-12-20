// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The endpoints MCP clients call without a session: the authorization server's metadata, the
//! token endpoint, the revocation endpoint, and the MCP server with its resource metadata. They run
//! neither the web nor the api group, so they hold no session or CSRF check and sit at the paths
//! RFC 8414, RFC 9728 and the metadata name.

use laravel::auth::Authenticate;
use laravel::http::middleware::{LimitBody, Throttle};
use laravel::prelude::*;

use crate::http::guards::McpTokens;
use crate::http::handlers::{mcp, mcp_metadata, oauth_metadata, oauth_revocations, oauth_tokens};
use crate::http::middleware::{keep_admin_apart, throttle_mcp_address, throttle_mcp_grant};

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.middleware(keep_admin_apart).group(|route| {
        route.get("/.well-known/oauth-authorization-server", oauth_metadata::show);
        // A client exchanges a code once and refreshes every ten minutes at most; the allowance per
        // address keeps a guesser from spending the lookups without end (ASVS 5.0 2.4.1).
        route
            .post("/oauth/token", oauth_tokens::store)
            .middleware(Throttle::per_minute(60).bucket("oauth-token"));
        route
            .post("/oauth/revoke", oauth_revocations::store)
            .middleware(Throttle::per_minute(60).bucket("oauth-revoke"));
        route.get("/.well-known/oauth-protected-resource", mcp_metadata::show);
        route.get("/.well-known/oauth-protected-resource/mcp", mcp_metadata::show);
        route.post("/mcp", mcp::store).middleware((
            LimitBody::megabytes(crate::mcp::MAX_BODY_MEGABYTES),
            throttle_mcp_address,
            Authenticate::via::<McpTokens>(),
            throttle_mcp_grant,
        ));
    });
}
