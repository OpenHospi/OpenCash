// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The amount, date and counterparty the uploader types of a document still to link.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use super::documents::linked;
use crate::models::{Document, DocumentId, Typed, User};

/// Sets what the uploader typed of a document still to link.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(document): Params<DocumentId>,
    Valid(typed): Valid<Typed>,
) -> laravel::Result<Redirect> {
    linked(Document::describe(&user, document, typed).await)?;

    Ok(Redirect::back())
}
