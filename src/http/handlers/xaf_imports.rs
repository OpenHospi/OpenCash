// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The XAF files a vereniging switches to OpenCash with: the current boekjaar up to the switch date
//! and the last one closed elsewhere (docs/ARCHITECTURE.md 4.12).

use std::borrow::Cow;

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use opencash_xaf::SplitError;

use super::document_pages::HEADERS;
use crate::http::handlers::beginbalans;
use crate::models::xaf_switch::{FileKind, Upload};
use crate::models::{LedgerPolicy, User, XafSwitch};
use crate::scan;

// NOTE: laravel-rust 0.4 validation.md, "Files": XML has nothing in its contents that `mimes`
// recognises, so the name is checked here and the reader refuses any file that is no XAF.
/// The audit files, each year one file or a first file with its continuation files, of at most
/// 32 MB together, the most the reader takes, and the switch date.
#[laravel::input]
#[validate(authenticated)]
pub struct Files {
    #[validate(
        max_items(20).message("xafParts"),
        extensions("xaf", "xml").message("xafKind"),
        max_kilobytes(32768).message("xafSize")
    )]
    #[serde(default)]
    pub closed: Vec<UploadedFile>,
    #[validate(
        max_items(20).message("xafParts"),
        extensions("xaf", "xml").message("xafKind"),
        max_kilobytes(32768).message("xafSize")
    )]
    #[serde(default)]
    pub current: Vec<UploadedFile>,
    pub switched_on: Option<Date>,
}

/// Reads the files and keeps them pending, for the penningmeester to map their accounts and codes.
pub async fn store(Authenticated(user): Authenticated<User>, Valid(files): Valid<Files>) -> laravel::Result<Redirect> {
    let closed = joined("closed", &files.closed).await?;
    let current = joined("current", &files.current).await?;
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

/// Reads the parts of one year, each scanned, and joins a first file with its continuation files;
/// `None` without a part.
async fn joined(field: &str, parts: &[UploadedFile]) -> laravel::Result<Option<Vec<u8>>> {
    let mut read = Vec::with_capacity(parts.len());
    for part in parts {
        let bytes = part.bytes().await?;
        if let Err(scan) = scan::check(&bytes).await {
            invalid!(field.to_owned() => scan.message());
        }
        read.push(bytes);
    }
    if read.is_empty() {
        return Ok(None);
    }
    let slices: Vec<&[u8]> = read.iter().map(Vec::as_slice).collect();
    let joined = match opencash_xaf::join(&slices) {
        Ok(Cow::Owned(joined)) => Some(joined),
        // One file, which needs no copy.
        Ok(Cow::Borrowed(_)) => None,
        Err(SplitError::Missing(number)) => invalid!(field.to_owned() => format!("xafPartMissing|{number}")),
        Err(SplitError::Twice(number)) => invalid!(field.to_owned() => format!("xafPartTwice|{number}")),
        Err(SplitError::TooLarge(_)) => invalid!(field.to_owned() => "xafSize"),
        Err(SplitError::NoFirst | SplitError::TwoFirst | SplitError::Totals | SplitError::OutOfRange(_)) => {
            invalid!(field.to_owned() => "xafParts")
        }
    };

    Ok(joined.or_else(|| read.pop()))
}
