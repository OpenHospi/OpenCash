// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The booking of a Congressus sale invoice from its proposal in Te verwerken.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{CongressusInvoice, CongressusInvoiceId, InvoiceBooking, User};

/// Books the invoice as the penningmeester confirmed or changed its proposal.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(invoice): Params<CongressusInvoiceId>,
    Valid(form): Valid<InvoiceBooking>,
) -> laravel::Result<Redirect> {
    CongressusInvoice::book(&user, "POST /te-verwerken/congressus/{invoice}/boeking", invoice, form).await?;

    Ok(Redirect::back())
}
