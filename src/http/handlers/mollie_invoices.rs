// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The deduction of the btw on Mollie's invoice in Te verwerken (docs/ARCHITECTURE.md 5.1).

use laravel::auth::Authenticated;
use laravel::http::RequestId;
use laravel::prelude::*;

use crate::http::handlers::language::Locale;
use crate::models::{MollieInvoice, MollieInvoiceId, MollieSettlementBooking, User};

/// Moves the btw of a Mollie invoice from the cost account the penningmeester chose to the
/// voorbelasting.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<MollieInvoiceId>,
    session: Session,
    request_id: RequestId,
    Valid(form): Valid<MollieSettlementBooking>,
) -> laravel::Result<Redirect> {
    let description = match session.get("locale").unwrap_or_default() {
        Locale::En => "Btw on a Mollie invoice".to_owned(),
        Locale::Nl => "Btw op een Mollie-factuur".to_owned(),
    };
    MollieInvoice::confirm(&user, &request_id.to_string(), id, form, description, None).await?;

    Ok(Redirect::back())
}
