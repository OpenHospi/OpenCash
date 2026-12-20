// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::http::middleware::Throttle;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use super::network;
use crate::config::mcp::McpLimits;
use crate::models::McpAccess;

/// Limits the requests of each client address before its token is looked up.
// NOTE: MCP 2026-07-28 `server/tools.mdx`, "Security Considerations": servers rate limit calls.
#[middleware]
pub async fn throttle_mcp_address(request: Request, next: Next) -> laravel::Result<Response> {
    let per_address = laravel::config().section::<McpLimits>().per_address;
    rate_limit::attempt(
        &format!("mcp|address:{}", network(request.ip())),
        Limit::per_minute(per_address),
    )
    .await??;

    Ok(next.run(request).await)
}

/// Limits the requests of each grant, once the token named it.
#[middleware]
pub async fn throttle_mcp_grant(request: Request, next: Next) -> laravel::Result<Response> {
    let grant = request.extension::<McpAccess>().or_abort(401)?.grant;
    let per_grant = laravel::config().section::<McpLimits>().per_grant;

    Throttle::per_minute(per_grant)
        .bucket("mcp-grant")
        .by(format!("grant:{grant}"))
        .handle(request, next)
        .await
}
