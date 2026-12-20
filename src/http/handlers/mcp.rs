// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The MCP endpoint: one JSON-RPC request per POST, answered with one JSON object.

use std::time::Instant;

use laravel::auth::Authenticated;
use laravel::http::RequestId;
use laravel::prelude::*;

use crate::http::guards::resource_metadata;
use crate::mcp::server::{self, Answer};
use crate::models::{McpAccess, User};

/// Answers a request of an MCP client inside the vereniging its token belongs to, under row-level
/// security, as the user the token acts for.
// NOTE: MCP 2026-07-28 `basic/index.mdx`, "Statelessness": the token and the request's own metadata
// decide everything, so no session exists; ASVS 5.0 16.2.5: the log names ids and the outcome only.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    request_id: RequestId,
    request: Request,
) -> laravel::Result<Response> {
    let access = *request.extension::<McpAccess>().or_abort(401)?;
    let started = Instant::now();
    let call = server::Request {
        protocol: request.header("mcp-protocol-version"),
        method: request.header("mcp-method"),
        name: request.header("mcp-name"),
        body: request.content().map_or(&[], |body| body.as_ref()),
    };
    let result = access
        .vereniging
        .scope(async || server::answer(&call, &user, access).await)
        .await;
    let (answer, trace) = match result {
        Ok(answered) => answered,
        Err(error) => {
            tracing::warn!(
                request = %request_id, grant = %access.grant, vereniging = %access.vereniging,
                status = error.status().as_u16(), "an MCP request failed"
            );
            return Err(error);
        }
    };
    let response = match answer {
        Answer::Json(status, body) => Json(body).with_status(status),
        Answer::Accepted => StatusCode::ACCEPTED.into_response(),
        // NOTE: RFC 6750 section 3.1 and MCP 2026-07-28 `basic/authorization/index.mdx`, "Runtime
        // Insufficient Scope Errors": the challenge names the scope the call needs.
        Answer::InsufficientScope(scope) => StatusCode::FORBIDDEN.into_response().with_header(
            "www-authenticate",
            format!(
                r#"Bearer error="insufficient_scope", scope="{}", resource_metadata="{}""#,
                scope.name(),
                resource_metadata()
            ),
        ),
    };
    tracing::info!(
        request = %request_id, grant = %access.grant, vereniging = %access.vereniging,
        method = trace.method.unwrap_or("-"), tool = trace.tool.unwrap_or("-"),
        status = response.status().as_u16(), millis = started.elapsed().as_millis(),
        "an MCP request was answered"
    );

    Ok(response)
}
