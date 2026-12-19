// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Another try at the Mollie webhook subscription that connecting could not make
//! (docs/ARCHITECTURE.md 5.1).

use laravel::auth::Authenticated;
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::url;

use crate::http::handlers::{integrations, mollie_webhooks};
use crate::integrations::Integration;
use crate::models::{IntegrationPolicy, MollieConnection, MollieConnectionError, User};
use crate::mollie::MollieError;

/// Subscribes the vereniging's Mollie connection to Mollie's webhooks again and says how it went.
pub async fn store(Authenticated(user): Authenticated<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    user.authorize(IntegrationPolicy::connect, ()).await?;
    let mut connection = MollieConnection::of(user.vereniging_id).await?.or_abort(404)?;
    let hook = url::route(mollie_webhooks::store, connection.id)?;
    let subscribed = async {
        let access = connection.access().await?;
        connection.subscribe(&access, &hook).await
    }
    .await;
    let outcome = match subscribed {
        Ok(()) => "webhook",
        Err(error) => match error.downcast_ref::<MollieConnectionError>() {
            Some(MollieConnectionError::Mollie(MollieError::Unreachable(_))) => "unreachable",
            Some(MollieConnectionError::Mollie(_)) => "webhookRefused",
            _ => return Err(error),
        },
    };
    inertia.flash("mollie", outcome);

    Ok(redirect!(integrations::show, Integration::Mollie.slug()))
}
