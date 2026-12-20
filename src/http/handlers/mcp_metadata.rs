// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The protected resource metadata of the MCP server.

use laravel::prelude::*;
use serde_json::json;

use crate::mcp::{self, Scope, Scopes};

/// Returns the metadata that points an MCP client at OpenCash as its authorization server. It names
/// the scopes a client asks for first; writing is asked for when a tool needs it.
// NOTE: RFC 9728 sections 2 and 3; MCP 2026-07-28 `basic/authorization/authorization-server-discovery.mdx`
// (both well-known forms) and `index.mdx`, "Refresh Tokens" (no `offline_access`).
pub async fn show() -> Json<serde_json::Value> {
    let scopes: Vec<&str> = Scopes::DEFAULT.iter().map(Scope::name).collect();

    Json(json!({
        "resource": mcp::resource(),
        "authorization_servers": [mcp::issuer()],
        "scopes_supported": scopes,
        "bearer_methods_supported": ["header"],
        "resource_name": "OpenCash",
    }))
}
