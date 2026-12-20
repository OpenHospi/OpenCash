// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The MCP page of Koppelingen: the switch, and to the penningmeester and the
//! aspirant-penningmeester every connected client of the vereniging with the user it acts for
//! (docs/ARCHITECTURE.md 4.15).

use laravel::auth::Authorizable;
use serde_json::{Value, json};

use crate::models::{McpGrant, McpGrantPolicy, User, switched_on};

/// Every connected client of the vereniging while the switch is on, with whether the user may end
/// them; null for a role that does not read the list.
pub(super) async fn details(user: &User) -> laravel::Result<Value> {
    if !switched_on(user.vereniging_id).await? || !user.can(McpGrantPolicy::view_any, ()).await? {
        return Ok(Value::Null);
    }

    Ok(json!({
        "connections": McpGrant::connected(user.vereniging_id, None).await?,
        "canRevoke": user.can(McpGrantPolicy::revoke_any, ()).await?,
    }))
}
