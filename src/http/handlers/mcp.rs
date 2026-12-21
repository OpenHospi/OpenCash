// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The MCP endpoint: rmcp's Streamable HTTP service, behind the bearer guard, the rate limits and
//! the scope check of the token.

use std::time::Instant;

use laravel::auth::Authenticated;
use laravel::http::RequestId;
use laravel::prelude::*;
use serde::Deserialize;

use crate::http::guards::resource_metadata;
use crate::mcp::server::{self, Caller};
use crate::mcp::tools;
use crate::models::{McpAccess, User};

/// The part of a JSON-RPC request the endpoint reads before rmcp does: the method, and the tool a
/// `tools/call` names.
#[derive(Deserialize, Default)]
struct Call {
    method: Option<String>,
    params: Option<CallParams>,
}

#[derive(Deserialize)]
struct CallParams {
    name: Option<String>,
}

/// The methods an MCP client sends: MCP 2026-07-28 `schema.ts`, `ClientRequest` and
/// `ClientNotification`.
const METHODS: [&str; 11] = [
    "server/discover",
    "completion/complete",
    "prompts/get",
    "prompts/list",
    "resources/list",
    "resources/templates/list",
    "resources/read",
    "subscriptions/listen",
    "tools/call",
    "tools/list",
    "notifications/cancelled",
];

/// Answers a request of an MCP client as the user its token acts for, inside the token's
/// vereniging.
// NOTE: MCP 2026-07-28 `basic/index.mdx`, "Statelessness": the token and the request's own metadata
// decide everything; ASVS 5.0 16.2.5: the log names ids and the outcome only.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    request_id: RequestId,
    mut request: Request,
) -> laravel::Result<Response> {
    let access = *request.extension::<McpAccess>().or_abort(401)?;
    laravel::context::add_hidden(crate::mcp::GRANT, access.grant);
    let started = Instant::now();
    let call: Call = request
        .content()
        .and_then(|body| serde_json::from_slice(body).ok())
        .unwrap_or_default();
    // NOTE: ASVS 5.0 16.4.1: the log takes only names OpenCash knows, never the client's own text.
    let tool = call.params.and_then(|params| params.name).map(|name| {
        tools::access(&name)
            .map(|_| name)
            .unwrap_or_else(|| "unknown".to_owned())
    });
    let method = call
        .method
        .map(|method| METHODS.into_iter().find(|&known| known == method).unwrap_or("unknown"));
    let method = method.unwrap_or_default();
    // NOTE: RFC 6750 section 3.1 and MCP 2026-07-28 `basic/authorization/index.mdx`, "Runtime
    // Insufficient Scope Errors": a call outside the token's scopes gets `403` with the scope.
    if method == "tools/call"
        && let Some(scope) = tool
            .as_deref()
            .and_then(tools::access)
            .map(|(scope, _)| scope)
            .filter(|&scope| !access.scopes.contains(scope))
    {
        log(&request_id, access, method, tool.as_deref(), 403, started);
        return Ok(StatusCode::FORBIDDEN.into_response().with_header(
            "www-authenticate",
            format!(
                r#"Bearer error="insufficient_scope", scope="{}", resource_metadata="{}""#,
                scope.name(),
                resource_metadata()
            ),
        ));
    }

    let (caller, mut jobs) = Caller::new(user, access);
    request.extensions_mut().insert(caller);
    let service = server::service()?;
    let answer = service.handle(request.into_http());
    tokio::pin!(answer);
    let mut failure = None;
    let response = loop {
        tokio::select! {
            response = &mut answer => break response,
            Some(job) = jobs.recv() => {
                if let Some(error) = job.await {
                    failure.get_or_insert(error);
                }
            }
        }
    };
    if let Some(error) = failure {
        tracing::warn!(
            request = %request_id, grant = %access.grant, vereniging = %access.vereniging,
            status = error.status().as_u16(), "an MCP request failed"
        );
        return Err(error);
    }
    log(
        &request_id,
        access,
        method,
        tool.as_deref(),
        response.status().as_u16(),
        started,
    );

    Ok(response.into_response())
}

/// Logs one answered request by its ids, method, tool name and status, never its content.
fn log(request: &RequestId, access: McpAccess, method: &str, tool: Option<&str>, status: u16, started: Instant) {
    tracing::info!(
        request = %request, grant = %access.grant, vereniging = %access.vereniging,
        method = if method.is_empty() { "-" } else { method }, tool = tool.unwrap_or("-"),
        status, millis = started.elapsed().as_millis(), "an MCP request was answered"
    );
}
