// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Renewing the bank's consent for a linked account at Ponto ("Toestemming vernieuwen").

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, HttpResponse, Inertia};
use laravel::prelude::*;
use laravel::url;

use crate::http::handlers::{integrations, ponto_authorizations};
use crate::integrations::Integration;
use crate::models::{IntegrationPolicy, PontoAccount, PontoConnection, PontoConnectionError, User};
use crate::ponto::{PontoClient, PontoError};

/// Sends the penningmeester to Ponto to renew the bank's consent for the account; the bank sends
/// them back to [`ponto_authorizations::show`]. When Ponto refuses or does not answer, the page
/// says so.
// NOTE: Ponto Connect v2 services, "Account Reauthorization": create the request with a
// `redirectUri` and send the customer to its redirect link.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(account): Params<i64>,
    ponto: Inject<PontoClient>,
    session: Session,
    inertia: Inertia,
) -> laravel::Result<HttpResponse> {
    user.authorize(IntegrationPolicy::connect, ()).await?;
    let vereniging = user.vereniging_id;
    let account = PontoAccount::query()
        .filter(PontoAccount::vereniging_id.eq(vereniging) & PontoAccount::id.eq(account))
        .first()
        .await?
        .or_abort(404)?;
    let redirect_uri = url::route(ponto_authorizations::show, ())?;
    let requested = match PontoConnection::access(vereniging, &ponto).await {
        Ok(Some(access)) => ponto
            .reauthorization(&access, &account.ponto_account_id.to_string(), &redirect_uri)
            .await
            .map_err(|error| outcome(&error)),
        Ok(None) => Err("refused"),
        Err(error) => match error.downcast_ref::<PontoConnectionError>() {
            Some(PontoConnectionError::Ponto(refused)) => Err(outcome(refused)),
            _ => return Err(error),
        },
    };
    match requested {
        Ok(location) => {
            session.put(ponto_authorizations::REAUTHORIZING, true);
            inertia::location(location)
        }
        Err(outcome) => {
            inertia.flash("ponto", outcome);
            inertia::location(url::route(integrations::show, Integration::Ponto.slug())?)
        }
    }
}

/// Names what went wrong at Ponto for the page.
const fn outcome(error: &PontoError) -> &'static str {
    match error {
        PontoError::Unreachable(_) => "unreachable",
        _ => "refused",
    }
}
