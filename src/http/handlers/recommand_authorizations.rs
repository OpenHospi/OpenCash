// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Recommand's answer to an authorization request: the browser returns here from Recommand.

use laravel::auth::Authenticated;
use laravel::http::RequestId;
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::url;
use serde::{Deserialize, Serialize};

use crate::http::handlers::integrations;
use crate::integrations::Integration;
use crate::models::{RecommandConnection, RecommandConnectionError, RecommandFetch, User, recommand_client_id};
use crate::oidc;
use crate::recommand::{self, RecommandError};

/// The session key of the authorization request this session started.
pub(crate) const PENDING: &str = "recommand_authorization";

/// What the session keeps of an authorization request: its `state` and PKCE verifier.
#[derive(Serialize, Deserialize)]
pub(crate) struct Pending {
    pub(crate) state: String,
    pub(crate) verifier: String,
}

/// Recommand's authorization response (RFC 6749 section 4.1.2, RFC 9207 section 2).
#[laravel::query]
pub struct Callback {
    code: Option<String>,
    state: Option<String>,
    iss: Option<String>,
    error: Option<String>,
}

/// Exchanges the code for tokens and stores the grant of the one team, or tells the penningmeester
/// why not. The pending request is pulled first, so each answer works once.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(callback): Query<Callback>,
    session: Session,
    inertia: Inertia,
    request_id: RequestId,
) -> laravel::Result<Redirect> {
    RecommandConnection::may_link(&user).await?;
    let pending = session.pull::<Pending>(PENDING);
    // NOTE: RFC 6749 section 10.12: the `state` must match the one this session sent; Recommand
    // docs, "OAuth for apps": check that `state` and `iss` are what you expect (RFC 9207).
    let pending = match (pending, &callback.state) {
        (Some(kept), Some(returned)) if oidc::same(returned.as_bytes(), kept.state.as_bytes()) => Some(kept),
        _ => None,
    };
    let issuer = callback.iss.as_deref() == Some(recommand::ISSUER);
    let outcome = match (pending, &callback.error, &callback.code) {
        (None, _, _) => "invalid",
        (Some(_), Some(_), _) | (Some(_), None, None) => "denied",
        (Some(_), None, Some(_)) if !issuer => "invalid",
        (Some(pending), None, Some(code)) => {
            match connect(&user, code, &pending.verifier, &request_id.to_string()).await {
                Ok(()) => {
                    RecommandFetch::requested(user.vereniging_id).await?;
                    "connected"
                }
                Err(error) => match error.downcast_ref::<RecommandConnectionError>() {
                    Some(RecommandConnectionError::MissingScope) => "scopes",
                    Some(RecommandConnectionError::Teams) => "teams",
                    Some(RecommandConnectionError::Taken) => "taken",
                    Some(RecommandConnectionError::OtherCompany) => "otherCompany",
                    Some(RecommandConnectionError::Recommand(
                        RecommandError::Unreachable(_) | RecommandError::Slow(_),
                    )) => "unreachable",
                    Some(RecommandConnectionError::Recommand(_)) => "refused",
                    _ => return Err(error),
                },
            }
        }
    };
    inertia.flash("recommand", outcome);

    Ok(redirect!(integrations::show, Integration::Recommand.slug()))
}

/// Exchanges the code and stores the grant; a grant OpenCash does not keep is revoked at once, so
/// no authorization is left behind at Recommand.
async fn connect(user: &User, code: &str, verifier: &str, source: &str) -> laravel::Result<()> {
    let client_id = recommand_client_id()?;
    let redirect_uri = url::route(show, ())?;
    let tokens = recommand::exchange(&client_id, code, &redirect_uri, verifier)
        .await
        .map_err(RecommandConnectionError::from)?;
    let refresh_token = tokens
        .refresh_token
        .as_deref()
        .ok_or(RecommandConnectionError::Recommand(RecommandError::Unreadable(
            "refresh token",
        )))?;
    let stored = match RecommandConnection::team(&tokens.teams) {
        Ok(team) => {
            let access = recommand::Access::new(tokens.access_token.clone(), team.id.clone());
            match RecommandConnection::check_company(user.vereniging_id, &access).await {
                Ok(()) => RecommandConnection::connect(user, &client_id, team, refresh_token, source).await,
                Err(error) => Err(error),
            }
        }
        Err(error) => Err(error.into()),
    };
    if stored.is_err()
        && let Err(error) = recommand::revoke(&client_id, refresh_token).await
    {
        tracing::warn!(error = %error, "a Recommand grant OpenCash does not keep could not be revoked");
    }

    stored.map(drop)
}
