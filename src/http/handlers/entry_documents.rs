// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Adds a document to a posted entry: a new upload, or one still to link.

use laravel::auth::Authenticated;
use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::validation::invalid;

use super::documents::{kept, linked_meanwhile};
use crate::models::{Document, DocumentId, JournalEntryId, User};

/// A new file, or a document without an entry.
#[laravel::input]
#[validate(authenticated)]
pub struct Addition {
    #[validate(
        mimes("pdf", "jpg", "png", "webp", "heif").message("documentKind"),
        max_kilobytes(10240).message("documentSize")
    )]
    pub files: Option<UploadedFile>,
    pub document: Option<DocumentId>,
}

/// Links an upload or a document still to link to the entry.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(entry): Params<JournalEntryId>,
    Valid(addition): Valid<Addition>,
) -> laravel::Result<Redirect> {
    match (addition.files, addition.document) {
        (Some(file), None) => {
            kept(Document::upload(&user, std::slice::from_ref(&file), Some(entry)).await).map(drop)?
        }
        (None, Some(document)) => linked_meanwhile(Document::link(&user, document, entry).await)?,
        _ => invalid!(files => "required"),
    }

    Ok(Redirect::back())
}
