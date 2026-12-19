// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The setting that books Mollie's proposals without a click (docs/ARCHITECTURE.md 4.12).

use laravel::auth::Authenticated;
use laravel::http::RequestId;
use laravel::prelude::*;

use crate::http::handlers::integrations;
use crate::integrations::Integration;
use crate::models::{MollieAutomatic, MollieConnection, User};

/// Turns the setting on or off as the penningmeester chose.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    request_id: RequestId,
    Valid(form): Valid<MollieAutomatic>,
) -> laravel::Result<Redirect> {
    MollieConnection::turn_automatic(&user, form, &request_id.to_string()).await?;

    Ok(redirect!(integrations::show, Integration::Mollie.slug()))
}
