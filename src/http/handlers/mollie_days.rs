// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The confirmation of a day's proposal of Mollie payments in Te verwerken (docs/ARCHITECTURE.md
//! 5.1).

use laravel::auth::Authenticated;
use laravel::http::RequestId;
use laravel::prelude::*;
use laravel::time::civil::Date;

use crate::http::handlers::language::Locale;
use crate::models::{MollieDayBooking, MollieTransaction, User};

/// Books the day's payments, refunds and chargebacks as the penningmeester coded them.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(on): Params<Date>,
    session: Session,
    request_id: RequestId,
    Valid(form): Valid<MollieDayBooking>,
) -> laravel::Result<Redirect> {
    let description = match session.get("locale").unwrap_or_default() {
        Locale::En => format!("Mollie payments {on}"),
        Locale::Nl => format!("Mollie-betalingen {}", on.strftime("%d-%m-%Y")),
    };
    MollieTransaction::confirm_day(&user, &request_id.to_string(), on, form, description, None).await?;

    Ok(Redirect::back())
}
