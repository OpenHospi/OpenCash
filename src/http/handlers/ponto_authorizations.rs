// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Ponto's answer to an authorization request: the browser returns here from Ponto.

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::RequestId;
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::url;
use serde::{Deserialize, Serialize};

use crate::http::handlers::integrations;
use crate::integrations::Integration;
use crate::models::{IntegrationPolicy, PontoConnection, PontoConnectionError, PontoRead, User};
use crate::oidc;
use crate::ponto::{Access, PontoClient, PontoError};

/// The session key of the authorization request this session started.
pub(crate) const PENDING: &str = "ponto_authorization";
/// The session key of a renewal of the bank's consent this session started at Ponto.
pub(crate) const REAUTHORIZING: &str = "ponto_reauthorization";

/// What the session keeps of an authorization request: its `state` and PKCE verifier.
#[derive(Serialize, Deserialize)]
pub(crate) struct Pending {
    pub(crate) state: String,
    pub(crate) verifier: String,
}

/// Ponto's authorization response (RFC 6749 section 4.1.2).
#[laravel::query]
pub struct Callback {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

/// Exchanges the code for tokens, reads the organisation and its accounts and stores them, or
/// tells the penningmeester why not.
///
/// The pending request is pulled first, so each answer works once.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(callback): Query<Callback>,
    ponto: Inject<PontoClient>,
    session: Session,
    inertia: Inertia,
    request_id: RequestId,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(IntegrationPolicy::connect, ()).await?;
    // NOTE: Ponto Connect v2 services, "Account Reauthorization": the bank sends the customer back
    // without a code; a read with a synchronization then takes the renewed consent's end.
    if callback.code.is_none() && callback.state.is_none() && session.pull::<bool>(REAUTHORIZING) == Some(true) {
        PontoRead::requested(user.vereniging_id, request.ip().to_string()).await?;
        inertia.flash("ponto", "reading");
        return Ok(redirect!(integrations::show, Integration::Ponto.slug()));
    }
    let pending = session.pull::<Pending>(PENDING);
    // NOTE: RFC 6749 section 10.12: the `state` must match the one this session sent.
    let pending = match (pending, &callback.state) {
        (Some(kept), Some(returned)) if oidc::same(returned.as_bytes(), kept.state.as_bytes()) => Some(kept),
        _ => None,
    };
    let outcome = match (pending, &callback.error, &callback.code) {
        (None, _, _) => "invalid",
        (Some(_), Some(_), _) | (Some(_), None, None) => "denied",
        (Some(pending), None, Some(code)) => {
            match connect(&user, &ponto, code, &pending.verifier, &request_id.to_string()).await {
                // NOTE: decision of 2026-12-19 on #181: the first link reads the accounts at once,
                // with a synchronization the penningmeester asks for (Ponto Connect v2, "Synchronizations").
                Ok(()) => {
                    PontoRead::requested(user.vereniging_id, request.ip().to_string()).await?;
                    "connected"
                }
                Err(error) => match error.downcast_ref::<PontoConnectionError>() {
                    Some(PontoConnectionError::MissingScope) => "scopes",
                    Some(PontoConnectionError::Taken) => "taken",
                    Some(PontoConnectionError::Ponto(PontoError::Unreachable(_))) => "unreachable",
                    Some(PontoConnectionError::Ponto(_)) => "refused",
                    _ => return Err(error),
                },
            }
        }
    };
    inertia.flash("ponto", outcome);

    Ok(redirect!(integrations::show, Integration::Ponto.slug()))
}

async fn connect(user: &User, ponto: &PontoClient, code: &str, verifier: &str, source: &str) -> laravel::Result<()> {
    let redirect_uri = url::route(show, ())?;
    let tokens = ponto
        .exchange(code, &redirect_uri, verifier)
        .await
        .map_err(PontoConnectionError::from)?;
    let access = Access::new(tokens.access_token.clone());
    let organization = ponto.user_info(&access).await.map_err(PontoConnectionError::from)?;
    let accounts = ponto.accounts(&access).await.map_err(PontoConnectionError::from)?;
    PontoConnection::connect(user, ponto, &tokens, &organization, &accounts, source).await?;

    Ok(())
}
