// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Linking and unlinking the vereniging's own Recommand team, through which it receives e-invoices
//! over Peppol.

use laravel::auth::Authenticated;
use laravel::inertia::{self, HttpResponse, Inertia};
use laravel::prelude::*;
use laravel::url;

use crate::http::handlers::{integrations, recommand_authorizations};
use crate::integrations::Integration;
use crate::models::{RecommandConnection, RecommandConnectionError, User, recommand_client_id};
use crate::ponto::Pkce;
use crate::recommand::{self, RecommandError};

/// Sends the penningmeester to Recommand to grant OpenCash the vereniging's team; the answer comes
/// back at [`recommand_authorizations::show`].
pub async fn store(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<HttpResponse> {
    RecommandConnection::may_link(&user).await?;
    let state = laravel::str::random(32);
    let pkce = Pkce::new();
    let location = recommand::authorization_url(
        &recommand_client_id()?,
        &url::route(recommand_authorizations::show, ())?,
        &state,
        &pkce,
    )
    .map_err(RecommandConnectionError::from)?;
    session.put(
        recommand_authorizations::PENDING,
        recommand_authorizations::Pending {
            state,
            verifier: pkce.verifier,
        },
    );

    inertia::location(location)
}

/// Revokes the grant at Recommand and forgets the token.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    inertia: Inertia,
    request_id: laravel::http::RequestId,
) -> laravel::Result<Redirect> {
    match RecommandConnection::disconnect(&user, &recommand_client_id()?, &request_id.to_string()).await {
        Err(error)
            if matches!(
                error.downcast_ref::<RecommandConnectionError>(),
                Some(RecommandConnectionError::Recommand(
                    RecommandError::Unreachable(_) | RecommandError::Slow(_) | RecommandError::Refused { .. }
                ))
            ) =>
        {
            inertia.flash("recommand", "unreachable");
        }
        result => result?,
    }

    Ok(redirect!(integrations::show, Integration::Recommand.slug()))
}
