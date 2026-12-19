// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Mollie's answer to an authorization request: the browser returns here from Mollie.

use laravel::auth::{Authenticated, Authorizable};
use laravel::config::Section;
use laravel::http::RequestId;
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::url;

use crate::config::mollie::Mollie;
use crate::http::handlers::{integrations, mollie_webhooks};
use crate::integrations::Integration;
use crate::models::{IntegrationPolicy, MollieConnection, MollieConnectionError, User};
use crate::mollie::{self, Access, MollieError};
use crate::oidc;

/// The session key of the `state` an authorization request bound.
pub(crate) const PENDING: &str = "mollie_authorization";

/// Mollie's authorization response (RFC 6749 section 4.1.2).
#[laravel::query]
pub struct Callback {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

/// Exchanges the code for tokens and stores them, or tells the penningmeester why not.
///
/// The pending state is pulled first, so each answer works once.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(callback): Query<Callback>,
    config: Section<Mollie>,
    session: Session,
    inertia: Inertia,
    request_id: RequestId,
) -> laravel::Result<Redirect> {
    user.authorize(IntegrationPolicy::connect, ()).await?;
    let pending = session.pull::<String>(PENDING);
    // NOTE: RFC 6749 section 10.12: the `state` must match the one this session sent.
    let matches = match (&pending, &callback.state) {
        (Some(kept), Some(returned)) => oidc::same(returned.as_bytes(), kept.as_bytes()),
        _ => false,
    };
    let outcome = if !matches {
        "invalid"
    } else if callback.error.is_some() {
        "denied"
    } else {
        let code = callback.code.as_deref().unwrap_or_default();
        match connect(&user, &config, code, &request_id.to_string()).await {
            Ok(()) => "connected",
            Err(error) => match error.downcast_ref::<MollieConnectionError>() {
                Some(MollieConnectionError::MissingScope) => "scopes",
                Some(MollieConnectionError::Mollie(MollieError::Unreachable(_))) => "unreachable",
                Some(MollieConnectionError::Mollie(_)) => "refused",
                _ => return Err(error),
            },
        }
    };
    inertia.flash("mollie", outcome);

    Ok(redirect!(integrations::show, Integration::Mollie.slug()))
}

async fn connect(user: &User, config: &Mollie, code: &str, source: &str) -> laravel::Result<()> {
    let app = config.app().ok_or(MollieConnectionError::NotConfigured)?;
    let redirect_uri = url::route(show, ())?;
    let tokens = mollie::exchange(app, &redirect_uri, code)
        .await
        .map_err(MollieConnectionError::from)?;
    let access = Access::connected(tokens.access_token.clone());
    let organization = mollie::organization(&access)
        .await
        .map_err(MollieConnectionError::from)?;
    let mut connection = MollieConnection::connect(user, &tokens, &organization, source).await?;
    let hook = url::route(mollie_webhooks::store, connection.id)?;
    // NOTE: docs/ARCHITECTURE.md 5.1: the scheduled pull is the source of truth and a webhook only
    // starts it sooner, so a subscription Mollie refuses leaves the connection whole.
    if let Err(error) = connection.subscribe(&access, &hook).await {
        tracing::warn!(connection = connection.id, error = %error, "the Mollie webhook subscription failed");
    }

    Ok(())
}
