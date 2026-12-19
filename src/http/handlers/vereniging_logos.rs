// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Logo: the bestuur uploads the vereniging's logo, its members see it at
//! once, and the sign-in list shows it once the OpenCash team approves it.

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::{RequestId, UploadedFile};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::task;
use laravel::validation::invalid;
use serde_json::json;

use crate::http::handlers::document_pages::HEADERS;
use crate::models::{
    Decoding, DocumentError, LogoPolicy, MAX_READ_TIME, RolePolicy, User, VerenigingId, VerenigingLogo, vereniging_logo,
};

/// A PNG, JPEG or WebP image of at most 2 MB; never an SVG, which can carry script.
// NOTE: laravel-rust 0.4 validation.md, "Files": `mimes` checks the contents (OWASP ASVS 5.0 5.2.2),
// and the server encodes the image again before it keeps it.
#[laravel::input]
#[validate(authorize(LogoPolicy::upload))]
pub struct Upload {
    #[validate(
        required.message("required"),
        mimes("png", "jpg", "webp").message("logoKind"),
        max_kilobytes(2048).message("logoSize")
    )]
    pub file: UploadedFile,
}

/// Shows the newest logo with the team's decision on it, and the upload to whoever may replace it.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(RolePolicy::view, ()).await?;
    let logo = VerenigingLogo::newest(user.vereniging_id).await?.map(|logo| {
        json!({
            "url": format!("/settings/logo/{}", logo.id),
            "decision": logo.decision,
            "reason": logo.reason,
        })
    });

    Ok(inertia::render(
        "Settings/Logo",
        props! {
            logo,
            canUpload => user.can(LogoPolicy::upload, ()).await?,
        },
    ))
}

/// Encodes the upload again and keeps it as the vereniging's newest logo, which waits for the team.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    request_id: RequestId,
    Valid(upload): Valid<Upload>,
) -> laravel::Result<Redirect> {
    let bytes = upload.file.bytes().await?.to_vec();
    let decoding = laravel::resolve::<Decoding>().await?;
    let slot = match decoding.slot().await {
        Ok(slot) => slot,
        Err(DocumentError::Busy) => invalid!(file => "documentBusy"),
        Err(error) => return Err(error.into()),
    };
    // The slot goes with the work, so a decode that outlives the time limit still holds it.
    let encoding = task::spawn_blocking(move || {
        let image = vereniging_logo::reencode(&bytes);
        drop(slot);
        image
    });
    let image = match task::timeout(MAX_READ_TIME, encoding).await {
        Err(_) => invalid!(file => "logoPixels"),
        Ok(joined) => match joined? {
            Ok(image) => image,
            Err(error) => invalid!(file => error.message()),
        },
    };
    VerenigingLogo::store(&user, image, &request_id.to_string()).await?;

    Ok(Redirect::back())
}

/// Serves a logo of the member's own vereniging, decided or not.
pub async fn show(Authenticated(user): Authenticated<User>, Params(logo): Params<i64>) -> laravel::Result<Response> {
    let logo = VerenigingLogo::query()
        .filter(VerenigingLogo::vereniging_id.eq(user.vereniging_id))
        .filter(VerenigingLogo::id.eq(logo))
        .first()
        .await?
        .or_abort(404)?;

    Ok(logo
        .image
        .with_headers(HEADERS)
        .with_header("content-type", "image/webp")
        .into_response())
}

/// Serves the logo the team approved last for a vereniging to anyone, for the sign-in list. The
/// address changes with every approval, so a browser keeps it.
pub async fn public(Params((vereniging, logo)): Params<(VerenigingId, i64)>) -> laravel::Result<Response> {
    let image = VerenigingLogo::approved(vereniging, logo).await?.or_abort(404)?;

    Ok(image
        .with_headers([HEADERS[0], HEADERS[1]])
        .with_header("cache-control", "public, max-age=31536000, immutable")
        .with_header("content-type", "image/webp")
        .into_response())
}
