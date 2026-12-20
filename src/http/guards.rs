// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The request guards that authenticate a request without a session.

use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::prelude::*;
use laravel::url;

use crate::mcp::Scopes;
use crate::models::{McpAccess, User};

/// Authenticates a request to the MCP server by its OAuth access token, and puts the grant's
/// [`McpAccess`] into the request.
#[singleton]
pub struct McpTokens;

impl RequestGuard for McpTokens {
    type User = User;

    // NOTE: RFC 6750 sections 2.1 and 3.1 and RFC 9728 section 5.1: every refusal is a `401` whose
    // challenge names the resource metadata, with `invalid_token` once a token was sent.
    async fn user(&self, request: &mut Request) -> laravel::Result<Option<User>> {
        let token = request.bearer_token().map(str::to_owned);
        let found = match token.as_deref() {
            Some(token) => McpAccess::of(token).await?,
            None => None,
        };
        let Some((access, user)) = found else {
            let error = if token.is_some() {
                r#"error="invalid_token", "#
            } else {
                ""
            };
            let challenge = format!(
                r#"Bearer {error}resource_metadata="{}", scope="{}""#,
                resource_metadata(),
                Scopes::DEFAULT
            );
            return Err(laravel::abort(401).with_header("www-authenticate", challenge));
        };
        request.extensions_mut().insert(access);

        Ok(Some(user))
    }
}

/// Returns where the MCP server's protected resource metadata is served.
// NOTE: RFC 9728 section 3.1: the well-known path with the resource's own path after it.
#[must_use]
pub fn resource_metadata() -> String {
    url::to("/.well-known/oauth-protected-resource/mcp")
}
