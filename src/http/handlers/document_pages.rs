// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The preview pages of a document, which the browser shows as images beside the booking.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{Document, DocumentId, User};

// NOTE: OWASP File Upload Cheat Sheet, "File Storage Location" and "Content-Type": a kept file is
// served with a fixed type, never sniffed, and in a sandbox in case a browser opens it on its own.
/// The headers of every file OpenCash serves from a document.
pub const HEADERS: [(&str, &str); 3] = [
    ("x-content-type-options", "nosniff"),
    (
        "content-security-policy",
        "default-src 'none'; sandbox; frame-ancestors 'none'",
    ),
    ("cache-control", "private, no-store"),
];

/// Serves preview page `page` of a document as a JPEG, drawn by OpenCash.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params((id, page)): Params<(DocumentId, i16)>,
) -> laravel::Result<Response> {
    let document = Document::of(&user, id).await?;
    let jpeg = document.page(page).await?;

    Ok(jpeg
        .with_headers(HEADERS)
        .with_header("content-type", "image/jpeg")
        .into_response())
}
