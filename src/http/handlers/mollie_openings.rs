// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The entry that brings the Mollie-saldo account to Mollie's balance at the start of the pull
//! (docs/ARCHITECTURE.md 5.1).

use laravel::auth::Authenticated;
use laravel::http::RequestId;
use laravel::prelude::*;

use crate::http::handlers::integrations;
use crate::integrations::Integration;
use crate::models::Locale;
use crate::models::{MollieConnection, MollieOpeningAccount, User};

/// Posts the opening entry against the account the penningmeester picked.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    request_id: RequestId,
    Valid(form): Valid<MollieOpeningAccount>,
) -> laravel::Result<Redirect> {
    let description = match session.get("locale").unwrap_or_default() {
        Locale::En => "Mollie opening balance",
        Locale::Nl => "Beginsaldo Mollie",
    };
    MollieConnection::post_opening(&user, form, description.to_owned(), &request_id.to_string()).await?;

    Ok(redirect!(integrations::show, Integration::Mollie.slug()))
}
