// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Mollie Connect: the OAuth flow through which a vereniging connects its own Mollie account, and
//! the calls OpenCash makes on its behalf (`docs/ARCHITECTURE.md` 5.1).

use laravel::config::app::Environment;
use laravel::http::client::{self, PendingRequest, Response};
use laravel::prelude::*;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use url::Url;

use crate::config::mollie::App;

// NOTE: Mollie OpenAPI (docs/specs/mollie-api), components.securitySchemes.oAuth: the authorize
// and token endpoints; the API base is its `servers` entry.
const AUTHORIZE: &str = "https://my.mollie.com/oauth2/authorize";
const TOKENS: &str = "https://api.mollie.com/oauth2/tokens";
const API: &str = "https://api.mollie.com/v2";

/// The permissions a vereniging grants OpenCash.
// NOTE: Mollie OpenAPI, the oAuth security of each call: the bookkeeping scopes, the balance
// report (get-balance-report), profiles and payment links to key a payment, refunds and webhooks
// for the payment.paid subscription. An added scope needs a new authorization.
pub const SCOPES: &str = "payments.read refunds.read settlements.read balances.read balance-reports.read invoices.read organizations.read profiles.read payment-links.read webhooks.read webhooks.write";

/// How long OpenCash waits for Mollie.
const TIMEOUT: i64 = 10;

/// Why a call to Mollie gave no answer OpenCash can use.
#[derive(Debug, thiserror::Error)]
pub enum MollieError {
    /// Mollie did not answer in time or could not be reached.
    #[error("Mollie could not be reached")]
    Unreachable(#[source] client::Error),
    /// Mollie answered with an error status, such as a refused code or a revoked token.
    #[error("Mollie refused the request with status {0}")]
    Refused(u16),
    /// Mollie's answer is not the document the call expects; the field names it, never a value.
    #[error("Mollie's answer has no valid {0}")]
    Unreadable(&'static str),
}

/// The tokens Mollie issues for a connected account.
#[derive(Deserialize)]
pub struct Tokens {
    /// Valid for an hour.
    pub access_token: String,
    /// Valid until revoked.
    pub refresh_token: String,
    /// The permissions the merchant granted, space-separated.
    pub scope: String,
}

/// What OpenCash calls the Mollie API with: a connected account's access token, or an API key.
pub struct Access {
    token: String,
    testmode: bool,
}

impl Access {
    /// An access token of a connected account, in test mode everywhere but production.
    // NOTE: Mollie OpenAPI, parameter `oauth-testmode`: an organisation-level token reaches test
    // entities only with `testmode=true`; a local or test server never touches live money.
    #[must_use]
    pub fn connected(access_token: String) -> Self {
        Self {
            token: access_token,
            testmode: !matches!(laravel::config().app.env, Environment::Production),
        }
    }

    /// Returns the API with the access's token and mode; callers add the method and path, such
    /// as `.get("/organizations/me")`.
    pub fn api(&self) -> PendingRequest {
        let api = client::base_url(API)
            .token(&self.token)
            .accept_json()
            .timeout(TIMEOUT.seconds());
        if self.testmode {
            api.query([("testmode", "true")])
        } else {
            api
        }
    }
}

/// The organisation a connected account belongs to.
#[derive(Debug, Deserialize)]
pub struct Organization {
    pub id: String,
    pub name: String,
}

/// Returns the URL that sends the penningmeester to Mollie to grant OpenCash access.
///
/// # Errors
///
/// Returns the URL parser's error, which the constant endpoint never gives.
// NOTE: Mollie docs "Onboard merchants", step 2: `client_id`, `redirect_uri`, `response_type`,
// `scope` and a random `state` against CSRF (RFC 6749 section 10.12).
pub fn authorization_url(app: App<'_>, redirect_uri: &str, state: &str) -> Result<String, url::ParseError> {
    let mut url = Url::parse(AUTHORIZE)?;
    url.query_pairs_mut()
        .append_pair("client_id", app.client_id)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("response_type", "code")
        .append_pair("scope", SCOPES)
        .append_pair("state", state)
        .append_pair("approval_prompt", "auto");

    Ok(url.into())
}

/// Exchanges the authorization code for the tokens.
///
/// # Errors
///
/// Returns a [`MollieError`] when Mollie refuses the code or does not answer.
// NOTE: Mollie docs "Generate tokens": client credentials by Basic authentication; the code lives
// 30 seconds ("Onboard merchants", step 3).
pub async fn exchange(app: App<'_>, redirect_uri: &str, code: &str) -> Result<Tokens, MollieError> {
    let request = client::post(TOKENS)
        .basic_auth(app.client_id, app.client_secret)
        .timeout(TIMEOUT.seconds())
        .form([
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
        ]);

    json(request, "token response").await
}

/// Exchanges the refresh token for a fresh access token.
///
/// # Errors
///
/// Returns a [`MollieError`] when Mollie refuses the token or does not answer.
pub async fn refresh(app: App<'_>, refresh_token: &str) -> Result<Tokens, MollieError> {
    let request = client::post(TOKENS)
        .basic_auth(app.client_id, app.client_secret)
        .timeout(TIMEOUT.seconds())
        .form([("grant_type", "refresh_token"), ("refresh_token", refresh_token)]);

    json(request, "token response").await
}

/// Revokes the refresh token, which ends the authorization of OpenCash at Mollie.
///
/// # Errors
///
/// Returns a [`MollieError`] when Mollie refuses or does not answer.
// NOTE: Mollie docs "Revoke tokens": `DELETE /oauth2/tokens` answers 204.
pub async fn revoke(app: App<'_>, refresh_token: &str) -> Result<(), MollieError> {
    let request = client::delete(TOKENS)
        .basic_auth(app.client_id, app.client_secret)
        .timeout(TIMEOUT.seconds())
        .form([("token_type_hint", "refresh_token"), ("token", refresh_token)]);
    send(request).await?;

    Ok(())
}

/// Reads the organisation of the access.
///
/// # Errors
///
/// Returns a [`MollieError`] when Mollie refuses or does not answer.
pub async fn organization(access: &Access) -> Result<Organization, MollieError> {
    json(access.api().get("/organizations/me"), "organization").await
}

/// Sends a request and returns its successful response.
///
/// # Errors
///
/// Returns [`MollieError::Unreachable`] without an answer and [`MollieError::Refused`] for an
/// error status.
pub async fn send(request: PendingRequest) -> Result<Response, MollieError> {
    let response = request.await.map_err(MollieError::Unreachable)?;
    if response.successful() {
        Ok(response)
    } else {
        Err(MollieError::Refused(response.status().as_u16()))
    }
}

/// Sends a request and reads its JSON answer as `T`.
///
/// # Errors
///
/// Returns the errors of [`send`] and [`MollieError::Unreadable`] naming `what`.
pub async fn json<T: DeserializeOwned>(request: PendingRequest, what: &'static str) -> Result<T, MollieError> {
    send(request).await?.json().map_err(|_| MollieError::Unreadable(what))
}
