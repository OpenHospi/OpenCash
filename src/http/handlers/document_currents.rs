// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Until when a document is current ("Actueel tot"), which sets how long OpenCash keeps it
//! (docs/ARCHITECTURE.md 4.11).

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{Current, Document, DocumentId, User};

/// Sets until when the document is current, or that it still runs.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(document): Params<DocumentId>,
    Valid(current): Valid<Current>,
) -> laravel::Result<Redirect> {
    Document::set_current(&user, document, current).await?;

    Ok(Redirect::back())
}
