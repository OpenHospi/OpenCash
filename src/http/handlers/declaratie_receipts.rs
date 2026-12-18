// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The preview pages of a declaratie's receipt, for its submitter and whoever reads every one.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use super::document_pages::HEADERS;
use crate::models::{Declaratie, DeclaratieId, User};

/// Serves preview page `page` of the receipt as a JPEG, drawn by OpenCash.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params((id, page)): Params<(DeclaratieId, i16)>,
) -> laravel::Result<Response> {
    let declaratie = Declaratie::of(&user, id).await?;
    let document = declaratie.receipt().await?.or_abort(404)?;
    let jpeg = document.page(page).await?;

    Ok(jpeg
        .with_headers(HEADERS)
        .with_header("content-type", "image/jpeg")
        .into_response())
}
