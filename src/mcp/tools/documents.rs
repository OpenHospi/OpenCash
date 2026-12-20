// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Files a client sends: a member's declaratie with its receipt, and documents for the ledger.

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use laravel::validation::{InvalidInput, Validate};
use rmcp::handler::server::tool::Extension;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::schemars::JsonSchema;
use rmcp::{Json, tool, tool_router};
use serde::{Deserialize, Serialize};

use super::caller;
use super::writes::once;
use crate::mcp::server::{Caller, McpServer};
use crate::models::{
    Declaratie, DeclaratieId, DeclaratieStatus, Document, DocumentError, DocumentId, JournalEntryId, MAX_KILOBYTES,
    ReadUpload, Submission,
};

/// The kinds a receipt may be, as the declaratie form takes them.
const RECEIPT_KINDS: [&str; 5] = ["application/pdf", "image/jpeg", "image/png", "image/webp", "image/heif"];

/// A file the client sends with a call.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct SentFile {
    /// The file's name, as OpenCash shows it.
    #[schemars(length(min = 1, max = 255))]
    name: String,
    /// The file's contents in base64 (RFC 4648 section 4), at most 10 MB once decoded.
    content: String,
}

impl SentFile {
    /// Decodes and reads the file in the request's task, before any database work, as the app
    /// reads an upload before its handler; a kind detected from its bytes that `takes` refuses is
    /// [`DocumentError::Kind`].
    async fn read(
        self,
        caller: &Caller,
        takes: fn(Option<&str>) -> bool,
    ) -> Result<Result<Arc<ReadUpload>, DocumentError>, String> {
        caller
            .unscoped(move |_| async move {
                let invalid = |message: &str| InvalidInput::new().with("file.content", message);
                let Ok(bytes) = STANDARD.decode(self.content.trim()) else {
                    return Err(invalid("base64").into());
                };
                let name = self.name.trim();
                if name.is_empty() || name.chars().count() > 255 {
                    return Err(InvalidInput::new().with("file.name", "required").into());
                }
                if bytes.len() as u64 > MAX_KILOBYTES * 1024 {
                    return Err(invalid("documentSize").into());
                }
                if !takes(infer::get(&bytes).map(|kind| kind.mime_type())) {
                    return Ok(Err(DocumentError::Kind));
                }
                Ok(Document::read_sent(name.to_owned(), bytes).await.map(Arc::new))
            })
            .await
    }
}

/// The error on the call's file for a file OpenCash does not keep, as the forms show it; any other
/// error unchanged.
fn refused(error: impl Into<laravel::Error>) -> laravel::Error {
    let error = error.into();
    match error.downcast_ref::<DocumentError>().and_then(DocumentError::message) {
        Some(message) => InvalidInput::new().with("file", message).into(),
        None => error,
    }
}

/// The arguments of `submit_declaratie`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct SubmitDeclaratieArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    declaratie: Submission,
    /// The receipt: a PDF or a JPEG, PNG, WebP or HEIF photo.
    receipt: SentFile,
}

/// The arguments of `upload_document`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct UploadDocumentArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    /// A PDF, a JPEG, PNG, WebP or HEIF photo, or a UBL e-invoice.
    file: SentFile,
    /// The posted entry the document belongs to; without one it waits in Te koppelen.
    entry: Option<JournalEntryId>,
}

/// The arguments of `link_document`.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub struct LinkDocumentArguments {
    /// A key the client makes up for this write, 1 to 100 characters; a call again with the same
    /// key answers what the first did and changes nothing.
    idempotency_key: String,
    /// A document without an entry.
    document: DocumentId,
    /// The posted entry it belongs to.
    entry: JournalEntryId,
}

/// A declaratie that was handed in.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct SubmittedOutput {
    id: DeclaratieId,
    status: DeclaratieStatus,
    /// Where it shows in OpenCash.
    link: String,
}

/// A document that was kept or linked.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct DocumentOutput {
    id: DocumentId,
    entry: Option<JournalEntryId>,
}

#[tool_router(router = documents, vis = "pub(super)")]
impl McpServer {
    /// Hands in a declaratie of the user with its receipt, as every member may; nothing is booked
    /// until the penningmeester approves it. A declaratie past the vereniging's deadline needs a
    /// `late_reason`.
    #[tool(
        title = "Declaratie indienen",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn submit_declaratie(
        &self,
        Parameters(arguments): Parameters<SubmitDeclaratieArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<SubmittedOutput>, String> {
        let SubmitDeclaratieArguments {
            idempotency_key,
            declaratie,
            receipt,
        } = arguments;
        let caller = caller(&parts)?;
        let read = receipt
            .read(caller, |kind| kind.is_some_and(|kind| RECEIPT_KINDS.contains(&kind)))
            .await?;
        once(caller, idempotency_key, "submit_declaratie", |user| async move {
            declaratie.validate().await?;
            let submitted = Declaratie::hand_in(&user, declaratie, async move || Some(read)).await?;
            Ok(SubmittedOutput {
                id: submitted.id,
                status: submitted.status,
                link: format!("/declaraties/{}", submitted.id),
            })
        })
        .await
    }

    /// Keeps a receipt, invoice or other document of the vereniging, linked to a posted entry or
    /// waiting to be linked.
    #[tool(
        title = "Document toevoegen",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn upload_document(
        &self,
        Parameters(arguments): Parameters<UploadDocumentArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<DocumentOutput>, String> {
        let UploadDocumentArguments {
            idempotency_key,
            file,
            entry,
        } = arguments;
        let caller = caller(&parts)?;
        // The decoder refuses what it does not keep, an e-invoice included.
        let read = file.read(caller, |_| true).await?;
        once(caller, idempotency_key, "upload_document", move |user| async move {
            let read = read.map_err(refused)?;
            let kept = Document::upload_read(&user, &read, entry).await.map_err(refused)?;
            Ok(DocumentOutput { id: kept.id, entry })
        })
        .await
    }

    /// Links a document that waits in Te koppelen to a posted entry; it stays linked.
    #[tool(
        title = "Document koppelen",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn link_document(
        &self,
        Parameters(arguments): Parameters<LinkDocumentArguments>,
        Extension(parts): Extension<http::request::Parts>,
    ) -> Result<Json<DocumentOutput>, String> {
        let LinkDocumentArguments {
            idempotency_key,
            document,
            entry,
        } = arguments;
        once(
            caller(&parts)?,
            idempotency_key,
            "link_document",
            move |user| async move {
                Document::link(&user, document, entry).await?;
                Ok(DocumentOutput {
                    id: document,
                    entry: Some(entry),
                })
            },
        )
        .await
    }
}
