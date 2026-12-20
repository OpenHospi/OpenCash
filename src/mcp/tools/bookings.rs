// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Concepts, bookings, corrections and subkostenplaatsen, written as the booking pages write them.

use laravel::validation::Validate;
use rmcp::handler::server::tool::Extension;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::schemars::JsonSchema;
use rmcp::{Json, tool, tool_router};
use serde::{Deserialize, Serialize};

use super::caller;
use super::writes::{once, reminded};
use crate::http::handlers::corrections::{self, Correction};
use crate::http::handlers::journal_entries;
use crate::http::handlers::subkostenplaatsen::NewSubkostenplaats;
use crate::mcp::server::McpServer;
use crate::models::{
    Booking, Concept, ConceptId, Draft, JournalEntry, JournalEntryId, Subkostenplaats, SubkostenplaatsId,
};

/// The arguments of `save_concept`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct SaveConceptArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    concept: Draft,
}

/// The arguments of `post_booking`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct PostBookingArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    booking: Booking,
    /// Why the booking is posted although it brings a kostenplaats to its warning threshold or
    /// over its begroting; only when a call without it was refused for that. Kept with the entry.
    override_reason: Option<String>,
}

/// The arguments of `correct_entry`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct CorrectEntryArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    /// The posted entry to correct.
    entry: JournalEntryId,
    correction: Correction,
}

/// The arguments of `create_subkostenplaats`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct CreateSubkostenplaatsArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    subkostenplaats: NewSubkostenplaats,
}

/// A saved concept.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct ConceptOutput {
    id: ConceptId,
    /// Where the author finishes it in OpenCash.
    link: String,
}

/// A posted entry.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct EntryOutput {
    id: JournalEntryId,
    /// Its number in its boekjaar.
    number: i64,
    /// Where it shows in OpenCash.
    link: String,
}

impl From<JournalEntry> for EntryOutput {
    fn from(entry: JournalEntry) -> Self {
        Self {
            id: entry.id,
            number: entry.number,
            link: format!("/boekingen/{}", entry.id),
        }
    }
}

/// A new subkostenplaats.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct SubkostenplaatsOutput {
    id: SubkostenplaatsId,
    /// Its number under the kostenplaats, 1 to 99.
    number: i16,
}

#[tool_router(router = bookings, vis = "pub(super)")]
impl McpServer {
    /// Saves a booking form as a concept of the user, for the user to finish and post in OpenCash;
    /// any field may still be empty.
    #[tool(
        title = "Concept opslaan",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn save_concept(
        &self,
        Parameters(arguments): Parameters<SaveConceptArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<ConceptOutput>, String> {
        let SaveConceptArguments {
            idempotency_key,
            concept,
        } = arguments;
        once(caller(&parts)?, idempotency_key, "save_concept", |user| async move {
            concept.validate().await?;
            let saved = Concept::save(&user, &concept).await?;
            Ok(ConceptOutput {
                id: saved.id,
                link: format!("/boekingen/nieuw?concept={}", saved.id),
            })
        })
        .await
    }

    /// Posts a booking as one balanced entry that cannot change afterwards, as the booking form
    /// does: Geld uit, Geld in, an Overboeking or a memoriaal. The entry shows the client's name.
    /// A booking that brings a kostenplaats to its warning threshold or over its begroting is
    /// refused until it is called again with an `override_reason`.
    #[tool(
        title = "Boeking boeken",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn post_booking(
        &self,
        Parameters(arguments): Parameters<PostBookingArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<EntryOutput>, String> {
        let PostBookingArguments {
            idempotency_key,
            booking,
            override_reason,
        } = arguments;
        once(caller(&parts)?, idempotency_key, "post_booking", |user| async move {
            booking.validate().await?;
            let (vereniging, date) = (user.vereniging_id, booking.date);
            let overridden = override_reason.filter(|reason| !reason.trim().is_empty());
            let posting = journal_entries::post(&user, booking, overridden.clone(), "MCP post_booking");
            let posted = reminded(vereniging, date, overridden.is_some(), "override_reason", posting).await?;
            Ok(posted.into())
        })
        .await
    }

    /// Corrects a posted entry: a reversal of it and a corrected memoriaal entry, both with the
    /// reason; returns the corrected entry.
    #[tool(
        title = "Boeking corrigeren",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn correct_entry(
        &self,
        Parameters(arguments): Parameters<CorrectEntryArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<EntryOutput>, String> {
        let CorrectEntryArguments {
            idempotency_key,
            entry,
            correction,
        } = arguments;
        once(
            caller(&parts)?,
            idempotency_key,
            "correct_entry",
            move |user| async move {
                correction.validate().await?;
                let corrected = corrections::correct(&user, entry, correction, "MCP correct_entry").await?;
                Ok(corrected.into())
            },
        )
        .await
    }

    /// Adds a subkostenplaats under a kostenplaats; it takes the next free number.
    #[tool(
        title = "Subkostenplaats toevoegen",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn create_subkostenplaats(
        &self,
        Parameters(arguments): Parameters<CreateSubkostenplaatsArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<SubkostenplaatsOutput>, String> {
        let CreateSubkostenplaatsArguments {
            idempotency_key,
            subkostenplaats,
        } = arguments;
        once(
            caller(&parts)?,
            idempotency_key,
            "create_subkostenplaats",
            |user| async move {
                subkostenplaats.validate().await?;
                let added = Subkostenplaats::add(&user, subkostenplaats.kostenplaats_id, &subkostenplaats.name).await?;
                Ok(SubkostenplaatsOutput {
                    id: added.id,
                    number: added.number,
                })
            },
        )
        .await
    }
}
