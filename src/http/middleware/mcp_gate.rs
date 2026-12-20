// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::http::middleware::Throttle;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use serde_json::json;
use url::Url;

use super::network;
use crate::config::mcp::McpLimits;
use crate::models::McpAccess;

/// Refuses a request to the MCP server from a browser page of another site, and limits the requests
/// of each client address before its token is looked up.
// NOTE: MCP 2026-07-28 `basic/transports/streamable-http.mdx`, "Security & Endpoint": a present
// `Origin` that is not allowed gets `403`; `server/tools.mdx`, "Security Considerations": rate limit.
#[middleware]
pub async fn guard_mcp(request: Request, next: Next) -> laravel::Result<Response> {
    if let Some(origin) = request.header("origin")
        && Some(origin) != own_origin().as_deref()
    {
        return Ok(Json(json!({
            "jsonrpc": "2.0",
            "error": { "code": -32600, "message": "This origin may not call the MCP server." },
        }))
        .with_status(403));
    }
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

/// The origin of OpenCash's own pages, the only one a browser may call the MCP server from.
fn own_origin() -> Option<String> {
    Url::parse(&laravel::config().app.url)
        .ok()
        .map(|url| url.origin().ascii_serialization())
}
