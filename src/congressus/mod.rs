// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Congressus API, called with the API key a vereniging gave OpenCash (`docs/ARCHITECTURE.md`
//! 4.4, "Congressus-API").

pub mod collection;
pub mod groups;
pub mod invoices;
pub mod members;
pub mod money;
pub mod proposal;
pub mod webhooks;

use std::borrow::Cow;
use std::time::Duration;

use laravel::errors::Status;
use laravel::http::client::{self, PendingRequest};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::outbound::{Answer, Api, Unanswered};

// NOTE: Congressus API v30 OpenAPI (docs/specs/congressus-api), `servers` and "Authentication": a
// bearer token against the v30 base. A page of 100 invoices is well under a megabyte.
const API: Api = Api {
    base: Cow::Borrowed("https://api.congressus.nl/v30"),
    client: None,
    wait: Duration::from_secs(10),
    max_bytes: 8 * 1024 * 1024,
    within: Duration::from_secs(30),
};

// NOTE: Congressus API v30, "Pagination": `page_size` is at most 100.
const PAGE_SIZE: u32 = 100;
/// The most pages one list reads, so a list reaches at most 2,000 items.
const MAX_PAGES: u32 = 20;

/// Why a call to Congressus gave no answer OpenCash can use.
#[derive(Debug, thiserror::Error, Status)]
pub enum CongressusError {
    /// Congressus did not answer in time or could not be reached.
    #[error("Congressus could not be reached")]
    #[status(502)]
    Unreachable(#[source] client::Error),
    /// The key is past its "Valid until" date.
    #[error("the Congressus API key has expired")]
    #[status(422)]
    Expired,
    /// Congressus refuses the key: revoked, unknown, or without the rights the call needs.
    #[error("Congressus refused the API key with status {0}")]
    #[status(422)]
    Refused(u16),
    /// The administration is over its rate limit; Congressus asks to wait this many seconds.
    #[error("Congressus asks to wait {0} seconds")]
    #[status(503)]
    RateLimited(u64),
    /// Congressus answered, but not with the JSON its API reference describes.
    #[error("Congressus answered with an unreadable body")]
    #[status(502)]
    Unreadable,
    /// Congressus answered with another error status.
    #[error("Congressus answered with status {0}")]
    #[status(502)]
    Failed(u16),
}

/// Calls the Congressus API with a vereniging's API key.
pub struct Congressus {
    key: String,
}

impl Congressus {
    /// Calls the API with `key`.
    #[must_use]
    pub fn new(key: String) -> Self {
        Self { key }
    }

    /// Returns the key, to store it encrypted.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Returns the API with the key; callers add the method and path, such as `.get("/vat-categories")`.
    pub fn api(&self) -> PendingRequest {
        API.request().token(&self.key)
    }

    /// Asks Congressus whether the key works, with the call the sale invoice sync makes first.
    ///
    /// # Errors
    ///
    /// Returns a [`CongressusError`] when the key does not work or Congressus does not answer.
    pub async fn check(&self) -> Result<(), CongressusError> {
        send(self.api().get("/vat-categories")).await.map(drop)
    }

    /// Reads every page of a list, up to [`MAX_PAGES`].
    async fn all<T: DeserializeOwned>(
        &self,
        path: &str,
        filter: &[(&str, String)],
    ) -> Result<Listed<T>, CongressusError> {
        let mut items = Vec::new();
        for page in 1..=MAX_PAGES {
            let mut query: Vec<(&str, String)> = filter.to_vec();
            query.push(("page", page.to_string()));
            query.push(("page_size", PAGE_SIZE.to_string()));
            let response = send(self.api().get(path).query(&query)).await?;
            let paged: Paged<T> = serde_json::from_str(&response.text()).map_err(|_| CongressusError::Unreadable)?;
            items.extend(paged.data);
            if !paged.has_next {
                return Ok(Listed { items, more: false });
            }
        }

        Ok(Listed { items, more: true })
    }
}

/// A list Congressus gave, and whether it holds more than OpenCash read.
#[derive(Debug)]
pub struct Listed<T> {
    pub items: Vec<T>,
    pub more: bool,
}

#[derive(Deserialize)]
struct Paged<T> {
    data: Vec<T>,
    has_next: bool,
}

impl From<Unanswered> for CongressusError {
    fn from(error: Unanswered) -> Self {
        match error {
            Unanswered::Unreachable(error) => Self::Unreachable(error),
            Unanswered::TooLarge(_) | Unanswered::Slow(_) => Self::Unreadable,
        }
    }
}

/// Sends a request and returns its successful answer, read within the caps of the API.
///
/// # Errors
///
/// Returns [`CongressusError::Unreachable`] without an answer, [`CongressusError::Unreadable`]
/// for one past a cap, and the error its status names.
pub async fn send(request: PendingRequest) -> Result<Answer, CongressusError> {
    let response = API.send::<CongressusError>(request).await?;
    if response.successful() {
        return Ok(response);
    }

    Err(refusal(&response))
}

fn refusal(response: &Answer) -> CongressusError {
    match response.status.as_u16() {
        // NOTE: Congressus API v30, "Authentication" and the changelog of 2026-11-05: past its
        // "Valid until" date a key gets `401` with "Your token has expired".
        401 if response.text().contains("Your token has expired") => CongressusError::Expired,
        // NOTE: Congressus API v30, "Rate limiting": a 429 carries `Retry-After` in seconds; one
        // without it waits a minute, the length of the shorter window.
        429 => CongressusError::RateLimited(
            response
                .header("retry-after")
                .and_then(|seconds| seconds.trim().parse().ok())
                .unwrap_or(60),
        ),
        status @ (401 | 403) => CongressusError::Refused(status),
        status => CongressusError::Failed(status),
    }
}
