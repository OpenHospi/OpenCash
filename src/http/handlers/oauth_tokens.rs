// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The token endpoint of OpenCash as the authorization server of MCP clients.

use laravel::http::RequestId;
use laravel::prelude::*;
use serde_json::json;

use crate::mcp::ACCESS_LIFETIME;
use crate::models::{McpGrant, OAuthError, Redemption, Refresh};

/// The parameters of a token request; which are required depends on the grant type.
#[laravel::input]
pub struct TokenRequest {
    grant_type: Option<String>,
    client_id: Option<String>,
    code: Option<String>,
    code_verifier: Option<String>,
    redirect_uri: Option<String>,
    refresh_token: Option<String>,
    scope: Option<String>,
    resource: Option<String>,
}

/// Exchanges an authorization code or a refresh token for an access token and a new refresh token.
// NOTE: draft-ietf-oauth-v2-1-13 3.2.2 to 3.2.4 (the answer is never cached), 4.1.3 and 4.3.1.
pub async fn store(request_id: RequestId, request: Request) -> laravel::Result<Response> {
    let Ok(input) = request.parse::<TokenRequest>() else {
        return Ok(refusal(OAuthError::InvalidRequest));
    };
    let source = request_id.to_string();
    let client_id = input.client_id.as_deref();
    let answer = match input.grant_type.as_deref() {
        Some("authorization_code") => match (input.code.as_deref(), input.code_verifier.as_deref(), client_id) {
            (Some(code), Some(code_verifier), Some(client_id)) => {
                let redemption = Redemption {
                    code,
                    client_id,
                    code_verifier,
                    redirect_uri: input.redirect_uri.as_deref(),
                    resource: input.resource.as_deref(),
                };
                McpGrant::redeem(redemption, &source).await?
            }
            _ => Err(OAuthError::InvalidRequest),
        },
        Some("refresh_token") => match (input.refresh_token.as_deref(), client_id) {
            (Some(refresh_token), Some(client_id)) => {
                let refresh = Refresh {
                    refresh_token,
                    client_id,
                    scope: input.scope.as_deref(),
                    resource: input.resource.as_deref(),
                };
                McpGrant::rotate(refresh, &source).await?
            }
            _ => Err(OAuthError::InvalidRequest),
        },
        Some(_) => Err(OAuthError::UnsupportedGrantType),
        None => Err(OAuthError::InvalidRequest),
    };

    Ok(match answer {
        Ok(issued) => Json(json!({
            "access_token": issued.access_token,
            "token_type": "Bearer",
            "expires_in": ACCESS_LIFETIME.as_secs(),
            "refresh_token": issued.refresh_token,
            "scope": issued.scopes.to_string(),
        }))
        .with_header("cache-control", "no-store"),
        Err(error) => refusal(error),
    })
}

/// Returns the `400` answer of a refused token or revocation request.
// NOTE: draft-ietf-oauth-v2-1-13 3.2.4: `400` with the error code; a public client never
// authenticates, so no `401` applies.
pub fn refusal(error: OAuthError) -> Response {
    tracing::info!(error = %error, "an OAuth request was refused");
    Json(json!({ "error": error.to_string() }))
        .with_status(400)
        .with_header("cache-control", "no-store")
}
