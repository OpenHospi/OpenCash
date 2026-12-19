// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Overslaan: Congressus sale invoices that leave Te verwerken without an entry.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{CongressusInvoice, Skipping, User};

/// Skips the chosen invoices at once.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Skipping>,
) -> laravel::Result<Redirect> {
    CongressusInvoice::skip(&user, "POST /te-verwerken/congressus/overslaan", form).await?;

    Ok(Redirect::back())
}
