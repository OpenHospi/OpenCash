// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The tools of the MCP server, plain functions whose doc comment is the description a client
//! reads, one module per area of the app. Tools that return what people wrote say so in it (MCP
//! 2026-07-28 `server/tools.mdx`, "Security Considerations"; OWASP LLM01).
//!
//! Each tool calls the model function the app's page for the same data calls, after
//! [`super::server`] checked the token's scope and the policy of that page.

mod boekjaren;
mod bookings;
mod decisions;
mod declaraties;
mod documents;
mod ledger;
mod mollie;
mod records;
mod reports;
mod te_verwerken;
pub mod writes;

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
    /// Booking (`LedgerPolicy::book`).
    Book,
    /// What only the penningmeester does: Te verwerken, relaties, deciding declaraties
    /// (`LedgerPolicy::configure`).
    Configure,
}

/// The scope a token needs for the tool of `name` and the page whose policy guards it, or `None`
/// for a name no tool has.
#[must_use]
pub fn access(name: &str) -> Option<(Scope, Page)> {
    let read = |page| Some((Scope::BoekhoudingLezen, page));
    let write = |page| Some((Scope::BoekhoudingSchrijven, page));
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
        "list_own_declaraties" | "submit_declaratie" => Some((Scope::Declaraties, Page::Own)),
        "save_concept"
        | "post_booking"
        | "correct_entry"
        | "create_subkostenplaats"
        | "upload_document"
        | "link_document" => write(Page::Book),
        "book_bank_line"
        | "decide_duplicate"
        | "book_congressus_invoice"
        | "skip_congressus_invoices"
        | "book_foreign_line"
        | "mark_bank_changes_seen"
        | "book_congressus_collection"
        | "write_off_congressus_invoice"
        | "book_mollie_day"
        | "book_mollie_settlement"
        | "book_mollie_invoice"
        | "mark_mollie_movement_handled"
        | "create_relatie"
        | "update_relatie"
        | "approve_declaratie"
        | "reject_declaratie" => write(Page::Configure),
        _ => None,
    }
}

/// Every tool of the server.
pub(super) fn router() -> ToolRouter<McpServer> {
    McpServer::boekjaren()
        + McpServer::bookings()
        + McpServer::declaraties()
        + McpServer::decisions()
        + McpServer::documents()
        + McpServer::records()
        + McpServer::ledger()
        + McpServer::mollie()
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
