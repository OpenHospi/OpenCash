// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The confirmation of a Mollie settlement's costs in Te verwerken (docs/ARCHITECTURE.md 5.1).

use laravel::auth::Authenticated;
use laravel::http::RequestId;
use laravel::prelude::*;

use crate::http::handlers::language::Locale;
use crate::models::{MollieSettlement, MollieSettlementBooking, MollieSettlementId, User};

/// Books the costs Mollie withheld from a settlement on the cost account the penningmeester chose.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<MollieSettlementId>,
    session: Session,
    request_id: RequestId,
    Valid(form): Valid<MollieSettlementBooking>,
) -> laravel::Result<Redirect> {
    let description = match session.get("locale").unwrap_or_default() {
        Locale::En => "Mollie costs of a settlement".to_owned(),
        Locale::Nl => "Mollie-kosten van een uitbetaling".to_owned(),
    };
    MollieSettlement::confirm(&user, &request_id.to_string(), id, form, description, None).await?;

    Ok(Redirect::back())
}
