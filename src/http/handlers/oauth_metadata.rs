// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The metadata of OpenCash as the authorization server of MCP clients.

use laravel::prelude::*;
use laravel::url;
use serde_json::json;

use crate::mcp::{self, Scope};

/// Returns the authorization server metadata, without a registration endpoint: clients register
/// with a Client ID Metadata Document only.
// NOTE: RFC 8414 sections 2 and 3; RFC 9207 section 3; MCP 2026-07-28
// `basic/authorization/client-registration.mdx`, "Advertising CIMD Support".
pub async fn show() -> Json<serde_json::Value> {
    Json(json!({
        "issuer": mcp::issuer(),
        "authorization_endpoint": url::to("/oauth/authorize"),
        "token_endpoint": url::to("/oauth/token"),
        "revocation_endpoint": url::to("/oauth/revoke"),
        "response_types_supported": ["code"],
        "response_modes_supported": ["query"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none"],
        "revocation_endpoint_auth_methods_supported": ["none"],
        "scopes_supported": Scope::ALL.map(Scope::name),
        "client_id_metadata_document_supported": true,
        "authorization_response_iss_parameter_supported": true,
    }))
}
