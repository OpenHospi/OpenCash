// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! "Nu ophalen": a sync of the Congressus sale invoices and members the penningmeester starts.

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::http::handlers::integrations;
use crate::integrations::Integration;
use crate::models::{CongressusKey, CongressusMemberSync, CongressusSync, IntegrationPolicy, User};

/// Queues a sync of the vereniging's sale invoices and members; the daily run does the same.
pub async fn store(Authenticated(user): Authenticated<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    user.authorize(IntegrationPolicy::connect, ()).await?;
    CongressusKey::of(user.vereniging_id).await?.or_abort(404)?;
    CongressusSync {
        vereniging: user.vereniging_id,
    }
    .dispatch()
    .await?;
    CongressusMemberSync {
        vereniging: user.vereniging_id,
    }
    .dispatch()
    .await?;

    inertia.flash("congressus", "queued");

    Ok(redirect!(integrations::show, Integration::Congressus.slug()))
}
