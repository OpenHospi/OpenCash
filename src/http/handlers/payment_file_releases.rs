// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's release of a declaratie from its payment file, so another file may pay it.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{DeclaratieId, PaymentFile, User};

/// Releases the declaratie from the payment file that holds it.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<DeclaratieId>,
) -> laravel::Result<Redirect> {
    PaymentFile::release(&user, "POST /declaraties/{declaratie}/vrijgave", id).await?;

    Ok(Redirect::back())
}
