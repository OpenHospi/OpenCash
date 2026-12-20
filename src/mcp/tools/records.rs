// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Relaties, added and changed as the Relaties page does.

use laravel::validation::Validate;
use rmcp::handler::server::tool::Extension;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::schemars::JsonSchema;
use rmcp::{Json, tool, tool_router};
use serde::{Deserialize, Serialize};

use super::caller;
use super::writes::once;
use crate::http::handlers::relaties::RelatieInput;
use crate::mcp::server::McpServer;
use crate::models::{Relatie, RelatieId};

/// The arguments of `create_relatie`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct CreateRelatieArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    relatie: RelatieInput,
}

/// The arguments of `update_relatie`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct UpdateRelatieArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    /// The relatie to change.
    id: RelatieId,
    /// Its name, kind and IBAN as they become; an IBAN left out is removed.
    relatie: RelatieInput,
}

/// A relatie that was added or changed.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct RelatieOutput {
    id: RelatieId,
    /// Where it shows in OpenCash.
    link: String,
}

impl From<RelatieId> for RelatieOutput {
    fn from(id: RelatieId) -> Self {
        Self {
            id,
            link: format!("/relaties/{id}"),
        }
    }
}

#[tool_router(router = records, vis = "pub(super)")]
impl McpServer {
    /// Adds a relatie (a debiteur or crediteur) with its name, kind and IBAN.
    #[tool(
        title = "Relatie toevoegen",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn create_relatie(
        &self,
        Parameters(arguments): Parameters<CreateRelatieArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<RelatieOutput>, String> {
        let CreateRelatieArguments {
            idempotency_key,
            relatie,
        } = arguments;
        once(caller(&parts)?, idempotency_key, "create_relatie", |user| async move {
            relatie.validate().await?;
            let iban = relatie.iban()?;
            Ok(Relatie::add(&user, relatie.apply(iban.as_ref())).await?.id.into())
        })
        .await
    }

    /// Renames a relatie and sets its kind and IBAN.
    #[tool(
        title = "Relatie wijzigen",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn update_relatie(
        &self,
        Parameters(arguments): Parameters<UpdateRelatieArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<RelatieOutput>, String> {
        let UpdateRelatieArguments {
            idempotency_key,
            id,
            relatie,
        } = arguments;
        once(
            caller(&parts)?,
            idempotency_key,
            "update_relatie",
            move |user| async move {
                relatie.validate().await?;
                let iban = relatie.iban()?;
                Relatie::of(&user, id)
                    .await?
                    .change(&user, relatie.apply(iban.as_ref()))
                    .await?;
                Ok(id.into())
            },
        )
        .await
    }
}
