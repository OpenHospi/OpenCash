// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The MCP-koppeling of the vereniging, switched on or off (docs/ARCHITECTURE.md 4.15).

use laravel::auth::Authenticated;
use laravel::http::RequestId;
use laravel::prelude::*;

use crate::http::handlers::integrations;
use crate::integrations::Integration;
use crate::models::{User, switch_mcp};

/// Switches the MCP-koppeling on.
pub async fn store(Authenticated(user): Authenticated<User>, request_id: RequestId) -> laravel::Result<Redirect> {
    switch_mcp(&user, true, &request_id.to_string()).await?;

    Ok(redirect!(integrations::show, Integration::Mcp.slug()))
}

/// Switches the MCP-koppeling off, which ends every connected client at once.
pub async fn destroy(Authenticated(user): Authenticated<User>, request_id: RequestId) -> laravel::Result<Redirect> {
    switch_mcp(&user, false, &request_id.to_string()).await?;

    Ok(redirect!(integrations::show, Integration::Mcp.slug()))
}
