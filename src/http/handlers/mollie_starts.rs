// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The day the Mollie pull reads back to and the Mollie-saldo account, chosen once after
//! connecting (docs/ARCHITECTURE.md 5.1).

use laravel::auth::Authenticated;
use laravel::http::RequestId;
use laravel::prelude::*;

use crate::http::handlers::integrations;
use crate::integrations::Integration;
use crate::models::{MollieConnection, MollieStart, User};

/// Keeps the start the penningmeester chose.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    request_id: RequestId,
    Valid(form): Valid<MollieStart>,
) -> laravel::Result<Redirect> {
    MollieConnection::choose_start(&user, form, &request_id.to_string()).await?;

    Ok(redirect!(integrations::show, Integration::Mollie.slug()))
}
