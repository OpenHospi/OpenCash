// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Linking and unlinking the vereniging's bank accounts through Ponto Connect.

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::RequestId;
use laravel::inertia::{self, HttpResponse, Inertia};
use laravel::prelude::*;
use laravel::url;

use crate::http::handlers::{integrations, ponto_authorizations};
use crate::integrations::Integration;
use crate::models::Locale;
use crate::models::{IntegrationPolicy, PontoConnection, PontoConnectionError, User};
use crate::ponto::{Pkce, PontoClient, PontoError};

/// Sends the penningmeester to Ponto to link the vereniging's organisation and choose its bank
/// accounts; the answer comes back at [`ponto_authorizations::show`].
pub async fn store(
    Authenticated(user): Authenticated<User>,
    ponto: Inject<PontoClient>,
    session: Session,
    request: Request,
) -> laravel::Result<HttpResponse> {
    user.authorize(IntegrationPolicy::connect, ()).await?;
    if !ponto.enabled() {
        return Err(PontoConnectionError::NotConfigured.into());
    }
    let state = laravel::str::random(32);
    let pkce = Pkce::new();
    let language = match Locale::of(&request) {
        Locale::En => "en",
        Locale::Nl => "nl",
    };
    let location = ponto
        .authorization_url(&url::route(ponto_authorizations::show, ())?, &state, &pkce, language)
        .map_err(PontoConnectionError::from)?;
    session.put(
        ponto_authorizations::PENDING,
        ponto_authorizations::Pending {
            state,
            verifier: pkce.verifier,
        },
    );

    inertia::location(location)
}

/// Ends the integration at Ponto, which stops Ponto's billing of it, and forgets the token.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    ponto: Inject<PontoClient>,
    inertia: Inertia,
    request_id: RequestId,
) -> laravel::Result<Redirect> {
    match PontoConnection::disconnect(&user, &ponto, &request_id.to_string()).await {
        Err(error)
            if matches!(
                error.downcast_ref::<PontoConnectionError>(),
                Some(PontoConnectionError::Ponto(
                    PontoError::Unreachable(_) | PontoError::Refused { .. }
                ))
            ) =>
        {
            inertia.flash("ponto", "unreachable");
        }
        result => result?,
    }

    Ok(redirect!(integrations::show, Integration::Ponto.slug()))
}
