// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Reads a customer's issuer over https only, never at a private, loopback, link-local or metadata
//! address, with a timeout and a size cap.

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use laravel::http::client::{Client, PendingRequest, reqwest};
use laravel::prelude::*;
use serde::de::DeserializeOwned;

use super::OidcError;
use crate::outbound::{self, PublicOnly};

/// The most an issuer's answer may hold; a discovery document or a JWKS is a few kilobytes.
const MAX_BYTES: usize = 64 * 1024;
/// The longest an issuer's answer may take to arrive whole.
const ANSWER_TIME: Duration = Duration::from_secs(5);

// NOTE: OWASP SSRF Prevention Cheat Sheet, "Case 2": no redirect is followed and no proxy from the
// environment is used.
static CLIENT: LazyLock<Client> = LazyLock::new(|| {
    Client::new()
        .timeout(5.seconds())
        .connect_timeout(3.seconds())
        .user_agent("OpenCash")
        .configure_transport(|transport| {
            transport
                .https_only(true)
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .retry(reqwest::retry::never())
                .dns_resolver(Arc::new(PublicOnly))
        })
});

pub(super) fn get(url: &str) -> PendingRequest {
    CLIENT.get(url)
}

pub(super) fn post(url: &str) -> PendingRequest {
    CLIENT.post(url)
}

/// Sends the request and reads a JSON answer of a successful status, within the size cap.
pub(super) async fn json<T: DeserializeOwned>(request: PendingRequest) -> Result<T, OidcError> {
    let (status, body) = answer(request).await?;
    if !(200..300).contains(&status) {
        tracing::info!(status, "an issuer answered with an error");
        return Err(OidcError::Unreachable);
    }

    serde_json::from_slice(&body).map_err(|_| OidcError::Unreachable)
}

/// Sends the request and reads the status and body of the answer, within the size cap.
pub(super) async fn answer(request: PendingRequest) -> Result<(u16, Vec<u8>), OidcError> {
    let answer = outbound::read(request.accept_json(), MAX_BYTES, ANSWER_TIME)
        .await
        .map_err(|error| {
            tracing::info!(error = %error, "an issuer could not be reached");
            OidcError::Unreachable
        })?;

    Ok((answer.status.as_u16(), answer.body))
}
