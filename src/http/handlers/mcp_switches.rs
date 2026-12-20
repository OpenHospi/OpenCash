// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The MCP-koppeling of the vereniging, switched on or off (docs/ARCHITECTURE.md 4.15).

use laravel::auth::Authenticated;
use laravel::http::RequestId;
use laravel::prelude::*;

use crate::http::handlers::integrations;
use crate::integrations::Integration;
use crate::models::{IntegrationPolicy, User, switch_mcp};

/// Where the switch goes.
#[laravel::input]
#[validate(authorize(IntegrationPolicy::connect))]
pub struct Switch {
    on: bool,
}

/// Switches the MCP-koppeling; off ends every connected client at once.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    request_id: RequestId,
    Valid(input): Valid<Switch>,
) -> laravel::Result<Redirect> {
    switch_mcp(&user, input.on, &request_id.to_string()).await?;

    Ok(redirect!(integrations::show, Integration::Mcp.slug()))
}
