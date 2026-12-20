// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! "Nu ophalen": a fetch of the Peppol inbox at Recommand the penningmeester starts.

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::http::handlers::integrations;
use crate::integrations::Integration;
use crate::models::{IntegrationPolicy, RecommandConnection, RecommandFetch, User};

/// Queues a fetch of the vereniging's inbox now.
pub async fn store(Authenticated(user): Authenticated<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    user.authorize(IntegrationPolicy::connect, ()).await?;
    RecommandConnection::of(user.vereniging_id).await?.or_abort(404)?;
    RecommandFetch::requested(user.vereniging_id).await?;

    inertia.flash("recommand", "fetching");

    Ok(redirect!(integrations::show, Integration::Recommand.slug()))
}
