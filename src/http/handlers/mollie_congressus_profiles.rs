// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Mollie website profile Congressus takes its payments through, marked by the penningmeester
//! (docs/ARCHITECTURE.md 5.1).

use laravel::auth::Authenticated;
use laravel::db;
use laravel::http::RequestId;
use laravel::prelude::*;

use crate::http::handlers::integrations;
use crate::integrations::Integration;
use crate::models::{MollieCongressusProfile, MollieConnection, User};

/// Keeps the profile the penningmeester marked, or clears it.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    request_id: RequestId,
    Valid(form): Valid<MollieCongressusProfile>,
) -> laravel::Result<Redirect> {
    let source = request_id.to_string();
    db::transaction(async |_| MollieConnection::choose_congressus_profile(&user, form, &source).await).await?;

    Ok(redirect!(integrations::show, Integration::Mollie.slug()))
}
