// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The boekjaren of the vereniging.

use laravel::time::civil::Date;
use rmcp::handler::server::tool::Extension;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::schemars::JsonSchema;
use rmcp::{Json, tool, tool_router};
use serde::Serialize;

use super::{NoArguments, caller};
use crate::mcp::server::McpServer;
use crate::models::{BoekjaarId, BoekjaarState, Boekjaren};

/// The boekjaren of the vereniging.
#[derive(Serialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct BoekjarenOutput {
    boekjaren: Vec<BoekjaarOutput>,
}

/// One boekjaar.
#[derive(Serialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "camelCase")]
struct BoekjaarOutput {
    id: BoekjaarId,
    label: String,
    #[schemars(with = "String", extend("format" = "date"))]
    starts_on: Date,
    #[schemars(with = "String", extend("format" = "date"))]
    ends_on: Date,
    state: BoekjaarState,
}

#[tool_router(router = boekjaren, vis = "pub(super)")]
impl McpServer {
    /// Lists the boekjaren (financial years) of the vereniging, the newest first, with their dates
    /// and whether each is open, afgesloten (closed) or vastgesteld (adopted by the ALV).
    #[tool(title = "Boekjaren", annotations(read_only_hint = true, open_world_hint = false))]
    async fn list_boekjaren(
        &self,
        Parameters(NoArguments {}): Parameters<NoArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<BoekjarenOutput>, String> {
        caller(&parts)?
            .run(|user| async move {
                let boekjaren = Boekjaren::all(user.vereniging_id)
                    .await?
                    .iter()
                    .map(|boekjaar| BoekjaarOutput {
                        id: boekjaar.id,
                        label: boekjaar.label(),
                        starts_on: boekjaar.starts_on,
                        ends_on: boekjaar.ends_on,
                        state: boekjaar.state,
                    })
                    .collect();
                Ok(Json(BoekjarenOutput { boekjaren }))
            })
            .await
    }
}
