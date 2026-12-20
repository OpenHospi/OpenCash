// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The file of a document as it is kept, to download.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use super::document_pages::HEADERS;
use crate::models::{Document, DocumentId, User};

/// Sends the kept file of a document as a download: the PDF or e-invoice as it came, or the photo.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<DocumentId>,
) -> laravel::Result<Response> {
    let document = Document::of(&user, id).await?;
    let (bytes, kind) = document.original().await?;

    Ok(bytes
        .with_headers(HEADERS)
        .with_header("content-type", kind.media_type())
        .with_header(
            "content-disposition",
            format!("attachment; filename=\"document-{id}.{}\"", kind.extension()),
        )
        .into_response())
}
