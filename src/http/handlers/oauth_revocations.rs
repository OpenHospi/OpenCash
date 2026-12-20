// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The revocation endpoint of OpenCash as the authorization server of MCP clients.

use laravel::http::RequestId;
use laravel::prelude::*;

use crate::http::handlers::oauth_tokens::refusal;
use crate::models::{McpGrant, OAuthError};

/// The parameters of a revocation request.
#[laravel::input]
pub struct RevocationRequest {
    token: Option<String>,
    client_id: Option<String>,
}

/// Revokes a token of the requesting client: an access token alone, a refresh token with its grant.
// NOTE: RFC 7009 2.1 and 2.2: `200` also for a token that is unknown or already revoked; the
// `token_type_hint` is optional and the token's own kind decides.
pub async fn store(request_id: RequestId, request: Request) -> laravel::Result<Response> {
    let Ok(RevocationRequest {
        token: Some(token),
        client_id: Some(client_id),
    }) = request.parse::<RevocationRequest>()
    else {
        return Ok(refusal(OAuthError::InvalidRequest));
    };

    Ok(
        match McpGrant::revoke(&token, &client_id, &request_id.to_string()).await? {
            Ok(()) => StatusCode::OK.with_header("cache-control", "no-store"),
            Err(error) => refusal(error),
        },
    )
}
