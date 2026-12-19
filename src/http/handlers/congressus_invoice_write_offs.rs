// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The write-off of an uncollectible Congressus sale invoice from Te verwerken.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{CongressusInvoice, CongressusInvoiceId, User, WriteOff};

/// Writes off what the invoice still has open, as the penningmeester confirmed.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(invoice): Params<CongressusInvoiceId>,
    Valid(form): Valid<WriteOff>,
) -> laravel::Result<Redirect> {
    CongressusInvoice::write_off(
        &user,
        "POST /te-verwerken/congressus/{invoice}/afboeking",
        invoice,
        form,
    )
    .await?;

    Ok(Redirect::back())
}
