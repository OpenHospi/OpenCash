// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The XAF of the last boekjaar a vereniging closed elsewhere, read in for the beginbalans
//! (docs/ARCHITECTURE.md 4.12).

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::UploadedFile;
use laravel::prelude::*;

use super::document_pages::HEADERS;
use crate::http::handlers::beginbalans;
use crate::models::{LedgerPolicy, User, XafImport};

// NOTE: laravel-rust 0.4 validation.md, "Files": XML has nothing in its contents that `mimes`
// recognises, so the name is checked here and the reader refuses any file that is no XAF 4.0.
/// One audit file of at most 32 MB, the most the reader takes.
#[laravel::input]
#[validate(authenticated)]
pub struct Upload {
    #[validate(
        required.message("required"),
        extensions("xaf", "xml").message("xafKind"),
        max_kilobytes(32768).message("xafSize")
    )]
    pub file: UploadedFile,
}

/// Reads the file and keeps it pending, for the penningmeester to map its accounts.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(upload): Valid<Upload>,
) -> laravel::Result<Redirect> {
    let bytes = upload.file.bytes().await?;
    XafImport::upload(&user, &bytes).await?;

    Ok(redirect!(beginbalans::show))
}

/// Sends the confirmed file as it came: the entries of the boekjaar before OpenCash.
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let import = XafImport::of(user.vereniging_id)
        .await?
        .filter(|import| import.journal_entry_id.is_some())
        .or_abort(404)?;
    let bytes = import.file().await?;

    Ok(bytes
        .with_headers(HEADERS)
        .with_header("content-type", "application/xml")
        .with_header(
            "content-disposition",
            format!("attachment; filename=\"auditfile-{}.xaf\"", import.fiscal_year),
        )
        .into_response())
}

/// Drops the pending file.
pub async fn destroy(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    XafImport::discard(&user).await?;

    Ok(redirect!(beginbalans::show))
}
