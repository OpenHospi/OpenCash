// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester takes a personal-data item out of a posted entry or its document.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{JournalEntryId, NewRedaction, Redaction, User};

/// Takes the item out and returns to the entry.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<JournalEntryId>,
    Valid(form): Valid<NewRedaction>,
) -> laravel::Result<Redirect> {
    Redaction::make(&user, "POST /boekingen/{entry}/verwijderingen", id, form).await?;

    Ok(Redirect::back())
}
