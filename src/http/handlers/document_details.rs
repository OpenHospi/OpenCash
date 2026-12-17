// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The amount, date and counterparty the uploader types of a document still to link.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Document, DocumentError, DocumentId, Typed, User};

/// Sets what the uploader typed of a document still to link.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(document): Params<DocumentId>,
    Valid(typed): Valid<Typed>,
) -> laravel::Result<Redirect> {
    match Document::describe(&user, document, typed).await {
        Err(error) if matches!(error.downcast_ref::<DocumentError>(), Some(DocumentError::Linked)) => {
            invalid!(document => "documentLinked")
        }
        result => result.map(|()| Redirect::back()),
    }
}
