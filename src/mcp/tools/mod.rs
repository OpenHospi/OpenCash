// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The tools of the MCP server, plain functions whose doc comment is the description a client
//! reads, one module per area of the app. Tools that return what people wrote say so in it (MCP
//! 2026-07-28 `server/tools.mdx`, "Security Considerations"; OWASP LLM01).
//!
//! Each tool calls the model function the app's page for the same data calls, after
//! [`super::server`] checked the token's scope and the policy of that page.

mod boekjaren;
mod declaraties;
mod ledger;
mod reports;
mod te_verwerken;

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::schemars::JsonSchema;
use serde::Deserialize;

use super::Scope;
use super::server::{Caller, McpServer};
use crate::models::BoekjaarId;

/// The policy of the app's page a tool reads from, which decides whether the user's role may call it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// A page of the ledger: every role (`LedgerPolicy::view`).
    Ledger,
    /// The chart of accounts: every role but the kascommissie (`RolePolicy::view`).
    Chart,
    /// The declaraties of every member (`DeclaratiePolicy::view_any`).
    Declaraties,
    /// The user's own declaraties: every member.
    Own,
}

/// The scope a token needs for the tool of `name` and the page whose policy guards it, or `None`
/// for a name no tool has.
#[must_use]
pub fn access(name: &str) -> Option<(Scope, Page)> {
    let read = |page| Some((Scope::BoekhoudingLezen, page));
    match name {
        "list_boekjaren"
        | "list_journal_entries"
        | "get_journal_entry"
        | "list_relaties"
        | "list_kostenplaatsen"
        | "list_te_verwerken"
        | "get_report" => read(Page::Ledger),
        "list_accounts" => read(Page::Chart),
        "list_declaraties" => read(Page::Declaraties),
        "list_own_declaraties" => Some((Scope::Declaraties, Page::Own)),
        _ => None,
    }
}

/// Every tool of the server.
pub(super) fn router() -> ToolRouter<McpServer> {
    McpServer::boekjaren()
        + McpServer::declaraties()
        + McpServer::ledger()
        + McpServer::reports()
        + McpServer::te_verwerken()
}

/// The caller of the request whose parts the tool received.
fn caller(parts: &http::request::Parts) -> Result<&Caller, String> {
    parts
        .extensions
        .get::<Caller>()
        .ok_or_else(|| "The request has no caller.".to_owned())
}

/// The arguments of a tool that takes none; any argument is refused.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct NoArguments {}

/// The arguments of a tool that reads one boekjaar.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct BoekjaarArguments {
    /// The id of the boekjaar from `list_boekjaren`; without it the one that holds today.
    boekjaar: Option<BoekjaarId>,
}
