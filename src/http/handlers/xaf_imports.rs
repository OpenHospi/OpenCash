// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The XAF files a vereniging switches to OpenCash with: the current boekjaar up to the switch date
//! and the last one closed elsewhere (docs/ARCHITECTURE.md 4.12).

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;

use super::document_pages::HEADERS;
use crate::http::handlers::beginbalans;
use crate::models::xaf_switch::{FileKind, Upload};
use crate::models::{LedgerPolicy, User, XafSwitch};
use crate::scan;

// NOTE: laravel-rust 0.4 validation.md, "Files": XML has nothing in its contents that `mimes`
// recognises, so the name is checked here and the reader refuses any file that is no XAF 4.0.
/// The audit files, each of at most 32 MB, the most the reader takes, and the switch date.
#[laravel::input]
#[validate(authenticated)]
pub struct Files {
    #[validate(extensions("xaf", "xml").message("xafKind"), max_kilobytes(32768).message("xafSize"))]
    pub closed: Option<UploadedFile>,
    #[validate(extensions("xaf", "xml").message("xafKind"), max_kilobytes(32768).message("xafSize"))]
    pub current: Option<UploadedFile>,
    pub switched_on: Option<Date>,
}

/// Reads the files and keeps them pending, for the penningmeester to map their accounts and codes.
pub async fn store(Authenticated(user): Authenticated<User>, Valid(files): Valid<Files>) -> laravel::Result<Redirect> {
    let closed = match &files.closed {
        Some(file) => Some(file.bytes().await?),
        None => None,
    };
    if let Some(bytes) = &closed
        && let Err(scan) = scan::check(bytes).await
    {
        invalid!(closed => scan.message());
    }
    let current = match &files.current {
        Some(file) => Some(file.bytes().await?),
        None => None,
    };
    if let Some(bytes) = &current
        && let Err(scan) = scan::check(bytes).await
    {
        invalid!(current => scan.message());
    }
    XafSwitch::read_in(
        &user,
        Upload {
            closed: closed.as_deref(),
            current: current.as_deref(),
            switched_on: files.switched_on,
        },
    )
    .await?;

    Ok(redirect!(beginbalans::show))
}

/// Which confirmed file to send.
#[laravel::query]
pub struct Kind {
    pub kind: FileKind,
}

/// Sends a confirmed file as it came: the entries of a boekjaar, or part of one, before OpenCash.
pub async fn show(Authenticated(user): Authenticated<User>, Query(kind): Query<Kind>) -> laravel::Result<Response> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let switch = XafSwitch::of(user.vereniging_id)
        .await?
        .filter(|switch| switch.journal_entry_id.is_some())
        .or_abort(404)?;
    let file = switch
        .files()
        .await?
        .into_iter()
        .find(|file| file.kind == kind.kind)
        .or_abort(404)?;
    let bytes = file.file().await?;

    Ok(bytes
        .with_headers(HEADERS)
        .with_header("content-type", "application/xml")
        .with_header(
            "content-disposition",
            format!("attachment; filename=\"auditfile-{}.xaf\"", file.fiscal_year),
        )
        .into_response())
}

/// Drops the pending files.
pub async fn destroy(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    XafSwitch::discard(&user).await?;

    Ok(redirect!(beginbalans::show))
}
