// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The MCP clients connected as the signed-in user, under Mijn account, and ending one
//! (docs/ARCHITECTURE.md 4.15).

use laravel::auth::Authenticated;
use laravel::http::RequestId;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{McpGrant, McpGrantId, User};

/// Lists the clients connected as the user, with the address a client connects to.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let connections = McpGrant::connected(user.vereniging_id, Some(user.id)).await?;

    Ok(inertia::render(
        "Account/Apps",
        props! { connections, endpoint => crate::mcp::resource() },
    ))
}

/// Ends a connected client: the user's own, or any as the penningmeester.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(grant): Params<McpGrantId>,
    request_id: RequestId,
) -> laravel::Result<Redirect> {
    McpGrant::disconnect(&user, grant, &request_id.to_string()).await?;

    Ok(Redirect::back())
}
