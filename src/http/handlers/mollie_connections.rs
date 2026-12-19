// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Connecting and disconnecting the vereniging's Mollie account through Mollie Connect.

use laravel::auth::{Authenticated, Authorizable};
use laravel::config::Section;
use laravel::http::RequestId;
use laravel::inertia::{self, HttpResponse, Inertia};
use laravel::prelude::*;
use laravel::url;

use crate::config::mollie::Mollie;
use crate::http::handlers::{integrations, mollie_authorizations};
use crate::integrations::Integration;
use crate::models::{IntegrationPolicy, MollieConnection, MollieConnectionError, User};
use crate::mollie::{self, MollieError};

/// Sends the penningmeester to Mollie to grant OpenCash access; the answer comes back at
/// [`mollie_authorizations::show`].
pub async fn store(
    Authenticated(user): Authenticated<User>,
    config: Section<Mollie>,
    session: Session,
) -> laravel::Result<HttpResponse> {
    user.authorize(IntegrationPolicy::connect, ()).await?;
    let app = config.app().ok_or(MollieConnectionError::NotConfigured)?;
    let state = laravel::str::random(32);
    let location = mollie::authorization_url(app, &url::route(mollie_authorizations::show, ())?, &state)?;
    session.put(mollie_authorizations::PENDING, state);

    inertia::location(location)
}

/// Revokes OpenCash's access at Mollie and forgets the tokens.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    inertia: Inertia,
    request_id: RequestId,
) -> laravel::Result<Redirect> {
    match MollieConnection::disconnect(&user, &request_id.to_string()).await {
        Err(error)
            if matches!(
                error.downcast_ref::<MollieConnectionError>(),
                Some(MollieConnectionError::Mollie(MollieError::Unreachable(_)))
            ) =>
        {
            inertia.flash("mollie", "unreachable");
        }
        result => result?,
    }

    Ok(redirect!(integrations::show, Integration::Mollie.slug()))
}
