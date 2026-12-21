// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's Mollie items of Te verwerken: the days of payments, the settlements,
//! Mollie's invoices and the movements OpenCash does not book.

use laravel::time::civil::Date;
use laravel::validation::Validate;
use rmcp::handler::server::tool::Extension;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::schemars::JsonSchema;
use rmcp::{Json, tool, tool_router};
use serde::{Deserialize, Serialize};

use super::bookings::EntryOutput;
use super::caller;
use super::writes::once;
use crate::mcp::server::McpServer;
use crate::models::{
    Locale, MollieDayBooking, MollieInvoice, MollieInvoiceId, MollieSettlement, MollieSettlementBooking,
    MollieSettlementId, MollieTransaction, MollieTransactionId, User,
};

/// The arguments of `book_mollie_day`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct BookMollieDayArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    /// The day of `mollieDays` in `list_te_verwerken`.
    #[schemars(with = "String", extend("format" = "date"))]
    on: Date,
    /// A coding for each waiting movement of the day.
    booking: MollieDayBooking,
}

/// The arguments of `book_mollie_settlement`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct BookMollieSettlementArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    /// The settlement of `mollieSettlements` in `list_te_verwerken`.
    settlement: MollieSettlementId,
    /// The cost account of Mollie's costs, with its kostenplaats.
    booking: MollieSettlementBooking,
}

/// The arguments of `book_mollie_invoice`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct BookMollieInvoiceArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    /// The invoice of `mollieInvoices` in `list_te_verwerken`.
    invoice: MollieInvoiceId,
    /// The cost account the settlements booked Mollie's costs on, with its kostenplaats.
    booking: MollieSettlementBooking,
}

/// The arguments of `mark_mollie_movement_handled`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct MarkMollieMovementArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    /// The movement of `mollieRefused` in `list_te_verwerken`.
    movement: MollieTransactionId,
}

/// A settlement that was booked: its entry, or none when Mollie withheld no costs.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct SettlementOutput {
    settlement: MollieSettlementId,
    entry: Option<EntryOutput>,
}

/// A movement marked as handled.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct HandledOutput {
    movement: MollieTransactionId,
}

/// The description of an entry, in the user's language as the page gives it in the session's.
async fn described(user: &User, dutch: String, english: &str) -> laravel::Result<String> {
    Ok(match user.language().await? {
        Locale::En => english.to_owned(),
        Locale::Nl => dutch,
    })
}

#[tool_router(router = mollie, vis = "pub(super)")]
impl McpServer {
    /// Books a day of Mollie payments, refunds and chargebacks of Te verwerken as one entry against
    /// the Mollie-saldo, with a coding for each movement of the day.
    #[tool(
        title = "Mollie-dag boeken",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn book_mollie_day(
        &self,
        Parameters(arguments): Parameters<BookMollieDayArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<EntryOutput>, String> {
        let BookMollieDayArguments {
            idempotency_key,
            on,
            booking,
        } = arguments;
        once(
            caller(&parts)?,
            idempotency_key,
            "book_mollie_day",
            move |user| async move {
                booking.validate().await?;
                let dutch = format!("Mollie-betalingen {}", on.strftime("%d-%m-%Y"));
                let description = described(&user, dutch, &format!("Mollie payments {on}")).await?;
                Ok(
                    MollieTransaction::confirm_day(&user, "MCP book_mollie_day", on, booking, description, None)
                        .await?
                        .into(),
                )
            },
        )
        .await
    }

    /// Books the costs Mollie withheld from a settlement of Te verwerken on the cost account
    /// given, against the Mollie-saldo; a settlement without costs is only marked booked.
    #[tool(
        title = "Mollie-uitbetaling boeken",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn book_mollie_settlement(
        &self,
        Parameters(arguments): Parameters<BookMollieSettlementArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<SettlementOutput>, String> {
        let BookMollieSettlementArguments {
            idempotency_key,
            settlement,
            booking,
        } = arguments;
        once(
            caller(&parts)?,
            idempotency_key,
            "book_mollie_settlement",
            move |user| async move {
                booking.validate().await?;
                let description = described(
                    &user,
                    "Mollie-kosten van een uitbetaling".to_owned(),
                    "Mollie costs of a settlement",
                )
                .await?;
                let entry = MollieSettlement::confirm(
                    &user,
                    "MCP book_mollie_settlement",
                    settlement,
                    booking,
                    description,
                    None,
                )
                .await?;
                Ok(SettlementOutput {
                    settlement,
                    entry: entry.map(Into::into),
                })
            },
        )
        .await
    }

    /// Moves the btw of a Mollie invoice of Te verwerken from the cost account given to the
    /// voorbelasting, on the invoice's date.
    #[tool(
        title = "Mollie-factuur boeken",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn book_mollie_invoice(
        &self,
        Parameters(arguments): Parameters<BookMollieInvoiceArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<EntryOutput>, String> {
        let BookMollieInvoiceArguments {
            idempotency_key,
            invoice,
            booking,
        } = arguments;
        once(
            caller(&parts)?,
            idempotency_key,
            "book_mollie_invoice",
            move |user| async move {
                booking.validate().await?;
                let description =
                    described(&user, "Btw op een Mollie-factuur".to_owned(), "Btw on a Mollie invoice").await?;
                Ok(
                    MollieInvoice::confirm(&user, "MCP book_mollie_invoice", invoice, booking, description, None)
                        .await?
                        .into(),
                )
            },
        )
        .await
    }

    /// Marks a Mollie movement of a kind OpenCash does not book, which the penningmeester booked
    /// by hand, as handled; it leaves Te verwerken.
    #[tool(
        title = "Mollie-beweging afgehandeld",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn mark_mollie_movement_handled(
        &self,
        Parameters(arguments): Parameters<MarkMollieMovementArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<HandledOutput>, String> {
        let MarkMollieMovementArguments {
            idempotency_key,
            movement,
        } = arguments;
        once(
            caller(&parts)?,
            idempotency_key,
            "mark_mollie_movement_handled",
            move |user| async move {
                MollieTransaction::handle(&user, "MCP mark_mollie_movement_handled", movement).await?;
                Ok(HandledOutput { movement })
            },
        )
        .await
    }
}
