// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's decisions: Te verwerken bank lines and the declaraties of members.

use laravel::validation::Validate;
use rmcp::handler::server::tool::Extension;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::schemars::JsonSchema;
use rmcp::{Json, tool, tool_router};
use serde::{Deserialize, Serialize};

use super::bookings::EntryOutput;
use super::caller;
use super::writes::{once, reminded};
use crate::mcp::server::McpServer;
use crate::models::{
    Approval, BankLine, BankLineId, CongressusCollection, CongressusInvoice, CongressusInvoiceId, Declaratie,
    DeclaratieId, DeclaratieStatus, Duplicate, ForeignLine, ForeignLineId, ForeignProcessing, InvoiceBooking,
    JournalEntryId, Processing, Rejection, Skipping, WriteOff,
};

/// The arguments of `book_bank_line`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct BookBankLineArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    /// The bank line of Te verwerken.
    line: BankLineId,
    booking: Processing,
}

/// The arguments of `decide_duplicate`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct DecideDuplicateArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    /// The bank line OpenCash marked as a possible duplicate.
    line: BankLineId,
    /// `confirmed` when it repeats the stored line and leaves Te verwerken, `kept` when it is a
    /// payment of its own.
    decision: Duplicate,
}

/// The arguments of `approve_declaratie`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct ApproveDeclaratieArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    declaratie: DeclaratieId,
    /// The booking of the approval; its `overridden` is the reason it is booked although it
    /// brings a kostenplaats to its warning threshold or over its begroting, given only when a
    /// call without it was refused for that.
    approval: Approval,
}

/// The arguments of `reject_declaratie`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct RejectDeclaratieArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    declaratie: DeclaratieId,
    rejection: Rejection,
}

/// The arguments of `book_congressus_invoice`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct BookCongressusInvoiceArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    /// The Congressus sale invoice of Te verwerken.
    invoice: CongressusInvoiceId,
    /// The proposal as it stands, or the accounts per btw percentage and the kostenplaats that
    /// replace it.
    booking: InvoiceBooking,
}

/// The arguments of `skip_congressus_invoices`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct SkipCongressusInvoicesArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    skipping: Skipping,
}

/// The arguments of `book_foreign_line`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct BookForeignLineArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    /// The line in another currency of `foreignLines` in `list_te_verwerken`.
    line: ForeignLineId,
    /// The account against the bank and the euro amount the bank booked; OpenCash converts nothing.
    booking: ForeignProcessing,
}

/// The arguments of `mark_bank_changes_seen`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct MarkBankChangesArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    /// The booked line of `changedByBank` in `list_te_verwerken`.
    line: BankLineId,
}

/// The arguments of `book_congressus_collection`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct BookCongressusCollectionArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    /// The bank line whose `congressus` proposal in `list_te_verwerken` has a `difference` of 0.
    line: BankLineId,
}

/// The arguments of `write_off_congressus_invoice`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct WriteOffCongressusInvoiceArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    /// The uncollectible invoice of `congressusInvoices` in `list_te_verwerken` with a `writeOff`.
    invoice: CongressusInvoiceId,
    /// The kostenplaats of the write-off.
    write_off: WriteOff,
}

/// A booked line whose changes by the bank were seen.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct SeenOutput {
    line: BankLineId,
}

/// The Congressus invoices that left Te verwerken without an entry.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct SkippedOutput {
    invoices: Vec<CongressusInvoiceId>,
}

/// The decision on a possible duplicate.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct DuplicateOutput {
    line: BankLineId,
    decision: Duplicate,
}

/// A declaratie that was decided.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct DecidedOutput {
    id: DeclaratieId,
    status: DeclaratieStatus,
    /// The entry that books an approval.
    entry: Option<JournalEntryId>,
}

#[tool_router(router = decisions, vis = "pub(super)")]
impl McpServer {
    /// Books a bank line of Te verwerken on an account, a recurring booking, an approved
    /// declaratie it repays or the open item of a relatie, as the penningmeester does on the page.
    #[tool(
        title = "Banklijn boeken",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn book_bank_line(
        &self,
        Parameters(arguments): Parameters<BookBankLineArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<EntryOutput>, String> {
        let BookBankLineArguments {
            idempotency_key,
            line,
            booking,
        } = arguments;
        once(
            caller(&parts)?,
            idempotency_key,
            "book_bank_line",
            move |user| async move {
                booking.validate().await?;
                Ok(BankLine::process(&user, "MCP book_bank_line", line, booking)
                    .await?
                    .into())
            },
        )
        .await
    }

    /// Decides on a bank line OpenCash marked as a possible duplicate of a stored line.
    #[tool(
        title = "Dubbele banklijn beoordelen",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn decide_duplicate(
        &self,
        Parameters(arguments): Parameters<DecideDuplicateArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<DuplicateOutput>, String> {
        let DecideDuplicateArguments {
            idempotency_key,
            line,
            decision,
        } = arguments;
        once(
            caller(&parts)?,
            idempotency_key,
            "decide_duplicate",
            move |user| async move {
                BankLine::decide(&user, "MCP decide_duplicate", line, decision).await?;
                Ok(DuplicateOutput { line, decision })
            },
        )
        .await
    }

    /// Books a Congressus sale invoice of Te verwerken on the revenue accounts of its proposal, or
    /// on the accounts per btw percentage given.
    #[tool(
        title = "Congressus-factuur boeken",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn book_congressus_invoice(
        &self,
        Parameters(arguments): Parameters<BookCongressusInvoiceArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<EntryOutput>, String> {
        let BookCongressusInvoiceArguments {
            idempotency_key,
            invoice,
            booking,
        } = arguments;
        once(
            caller(&parts)?,
            idempotency_key,
            "book_congressus_invoice",
            move |user| async move {
                booking.validate().await?;
                Ok(
                    CongressusInvoice::book(&user, "MCP book_congressus_invoice", invoice, booking)
                        .await?
                        .into(),
                )
            },
        )
        .await
    }

    /// Books a bank line in another currency of Te verwerken as a memoriaal on its date, at the
    /// euro amount given, against the account given.
    #[tool(
        title = "Valutaregel boeken",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn book_foreign_line(
        &self,
        Parameters(arguments): Parameters<BookForeignLineArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<EntryOutput>, String> {
        let BookForeignLineArguments {
            idempotency_key,
            line,
            booking,
        } = arguments;
        once(
            caller(&parts)?,
            idempotency_key,
            "book_foreign_line",
            move |user| async move {
                booking.validate().await?;
                Ok(ForeignLine::process(&user, "MCP book_foreign_line", line, booking)
                    .await?
                    .into())
            },
        )
        .await
    }

    /// Marks what the bank changed in a booked line as seen, which takes the warning off Te
    /// verwerken; the entry stays as it was booked, and a correction is a new entry.
    #[tool(
        title = "Bankwijziging gezien",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn mark_bank_changes_seen(
        &self,
        Parameters(arguments): Parameters<MarkBankChangesArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<SeenOutput>, String> {
        let MarkBankChangesArguments { idempotency_key, line } = arguments;
        once(
            caller(&parts)?,
            idempotency_key,
            "mark_bank_changes_seen",
            move |user| async move {
                BankLine::see_bank_changes(&user, "MCP mark_bank_changes_seen", line).await?;
                Ok(SeenOutput { line })
            },
        )
        .await
    }

    /// Books a bank line of Te verwerken as the direct debit or storno of the Congressus invoices
    /// its proposal names, against each invoice's receivable.
    #[tool(
        title = "Incasso boeken",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn book_congressus_collection(
        &self,
        Parameters(arguments): Parameters<BookCongressusCollectionArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<EntryOutput>, String> {
        let BookCongressusCollectionArguments { idempotency_key, line } = arguments;
        once(
            caller(&parts)?,
            idempotency_key,
            "book_congressus_collection",
            move |user| async move {
                Ok(
                    CongressusCollection::collect(&user, "MCP book_congressus_collection", line)
                        .await?
                        .into(),
                )
            },
        )
        .await
    }

    /// Writes off what an uncollectible Congressus invoice still has open: Oninbare contributie
    /// against the receivable, today.
    #[tool(
        title = "Congressus-factuur afboeken",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn write_off_congressus_invoice(
        &self,
        Parameters(arguments): Parameters<WriteOffCongressusInvoiceArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<EntryOutput>, String> {
        let WriteOffCongressusInvoiceArguments {
            idempotency_key,
            invoice,
            write_off,
        } = arguments;
        once(
            caller(&parts)?,
            idempotency_key,
            "write_off_congressus_invoice",
            move |user| async move {
                write_off.validate().await?;
                Ok(
                    CongressusInvoice::write_off(&user, "MCP write_off_congressus_invoice", invoice, write_off)
                        .await?
                        .into(),
                )
            },
        )
        .await
    }

    /// Skips Congressus sale invoices of Te verwerken: they leave it without an entry.
    #[tool(
        title = "Congressus-facturen overslaan",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn skip_congressus_invoices(
        &self,
        Parameters(arguments): Parameters<SkipCongressusInvoicesArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<SkippedOutput>, String> {
        let SkipCongressusInvoicesArguments {
            idempotency_key,
            skipping,
        } = arguments;
        once(
            caller(&parts)?,
            idempotency_key,
            "skip_congressus_invoices",
            |user| async move {
                skipping.validate().await?;
                let invoices = skipping.invoices.clone();
                CongressusInvoice::skip(&user, "MCP skip_congressus_invoices", skipping).await?;
                Ok(SkippedOutput { invoices })
            },
        )
        .await
    }

    /// Approves a member's declaratie and books it as owed to the member, on the account,
    /// kostenplaats and subkostenplaats given. The kostenplaats is required, the subkostenplaats
    /// when the kostenplaats has active ones, and `btw` (`hoog`, `laag` or `geen`) while the
    /// vereniging is btw-plichtig on the date of the expense. Nobody approves their own
    /// declaratie. An approval that brings a kostenplaats to its warning threshold or over its
    /// begroting is refused until it is called again with `approval.overridden`.
    #[tool(
        title = "Declaratie goedkeuren",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn approve_declaratie(
        &self,
        Parameters(arguments): Parameters<ApproveDeclaratieArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<DecidedOutput>, String> {
        let ApproveDeclaratieArguments {
            idempotency_key,
            declaratie,
            approval,
        } = arguments;
        once(
            caller(&parts)?,
            idempotency_key,
            "approve_declaratie",
            move |user| async move {
                approval.validate().await?;
                let spent_on = Declaratie::of(&user, declaratie).await?.spent_on;
                let overridden = approval
                    .overridden
                    .as_deref()
                    .is_some_and(|reason| !reason.trim().is_empty());
                let approving = Declaratie::approve(&user, "MCP approve_declaratie", declaratie, approval);
                let approved = reminded(
                    user.vereniging_id,
                    spent_on,
                    overridden,
                    "approval.overridden",
                    approving,
                )
                .await?;
                Ok(DecidedOutput {
                    id: approved.id,
                    status: approved.status,
                    entry: approved.journal_entry_id,
                })
            },
        )
        .await
    }

    /// Rejects a member's declaratie with a reason the member reads; nothing is booked. Nobody
    /// rejects their own declaratie.
    #[tool(
        title = "Declaratie afwijzen",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn reject_declaratie(
        &self,
        Parameters(arguments): Parameters<RejectDeclaratieArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<DecidedOutput>, String> {
        let RejectDeclaratieArguments {
            idempotency_key,
            declaratie,
            rejection,
        } = arguments;
        once(
            caller(&parts)?,
            idempotency_key,
            "reject_declaratie",
            move |user| async move {
                rejection.validate().await?;
                Declaratie::reject(&user, declaratie, rejection).await?;
                Ok(DecidedOutput {
                    id: declaratie,
                    status: DeclaratieStatus::Afgewezen,
                    entry: None,
                })
            },
        )
        .await
    }
}
