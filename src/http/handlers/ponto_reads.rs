// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! "Nu verversen": a read of the bank accounts through Ponto the penningmeester starts.

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::http::handlers::integrations;
use crate::integrations::Integration;
use crate::models::{IntegrationPolicy, PontoConnection, PontoRead, User};

/// Queues a read that first has Ponto synchronize the accounts with the bank, with the address of
/// the penningmeester who asks; the schedule reads without it.
// NOTE: Ponto Connect v2 services, "Synchronizations": a synchronization OpenCash asks for needs the
// customer present and their genuine IP address.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    inertia: Inertia,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(IntegrationPolicy::connect, ()).await?;
    PontoConnection::of(user.vereniging_id).await?.or_abort(404)?;
    PontoRead {
        vereniging: user.vereniging_id,
        customer_ip: Some(request.ip().to_string()),
    }
    .dispatch()
    .await?;

    inertia.flash("ponto", "reading");

    Ok(redirect!(integrations::show, Integration::Ponto.slug()))
}
