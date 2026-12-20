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

use laravel::cache::{self, LockTimeout};
use laravel::errors::Status;
use laravel::http::client::{self, PendingRequest};
use laravel::queue::{Attempt, Next, middleware};
use laravel::task;
use laravel::time::SignedDuration;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::models::VerenigingId;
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
/// The most pages one list reads, so a list reaches at most 20,000 items; a longer list is an
/// outcome the Koppelingen page shows.
pub const MAX_PAGES: u32 = 200;

/// The least time between two requests for one vereniging.
const MIN_GAP: Duration = Duration::from_millis(250);
/// The share of the window left, in percent, below which requests spread over what is left.
const SLOW_BELOW_PERCENT: u64 = 20;
/// The longest the gate sleeps before a request; a longer wait releases the job instead.
const MAX_SLEEP: Duration = Duration::from_secs(10);
/// How long a request may wait for the request of another job of the same vereniging.
const LOCK_WAIT: Duration = Duration::from_secs(60);
/// The longest one turn at the gate holds the lock: the sleep plus the answer, with room to spare.
const LOCK_HOLD: SignedDuration = SignedDuration::from_secs(60);
/// The most seconds added to a wait, so released jobs do not all come back at once.
const MAX_JITTER_SECONDS: u64 = 30;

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
    /// OpenCash's own gate could not keep its pace: the cache that holds it failed.
    #[error("the Congressus request gate failed")]
    #[status(503)]
    Gate(#[source] Box<dyn std::error::Error + Send + Sync>),
}

impl CongressusError {
    /// Returns the key of the message a page shows when Congressus gave no answer.
    #[must_use]
    pub fn key(&self) -> &'static str {
        match self {
            Self::Expired => "congressusExpired",
            Self::Refused(_) => "congressusRefused",
            Self::RateLimited(_) => "congressusBusy",
            Self::Unreachable(_) | Self::Unreadable | Self::Failed(_) | Self::Gate(_) => "congressusUnreachable",
        }
    }
}

/// Calls the Congressus API with a vereniging's API key, one request at a time per vereniging.
pub struct Congressus {
    vereniging: VerenigingId,
    key: String,
}

impl Congressus {
    /// Calls the API for `vereniging` with `key`.
    #[must_use]
    pub fn new(vereniging: VerenigingId, key: String) -> Self {
        Self { vereniging, key }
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
        self.send(self.api().get("/vat-categories")).await.map(drop)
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
            let response = self.send(self.api().get(path).query(&query)).await?;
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

impl Congressus {
    /// Sends a request through the vereniging's gate and returns its successful answer, read
    /// within the caps of the API.
    ///
    /// The gate lets one request of the vereniging through at a time, at least [`MIN_GAP`] after
    /// the one before, and further apart when the window Congressus reports runs low.
    ///
    /// # Errors
    ///
    /// Returns [`CongressusError::RateLimited`] when the vereniging has to wait longer than the gate
    /// sleeps or another job holds the gate too long, [`CongressusError::Gate`] when the cache
    /// fails, [`CongressusError::Unreachable`] without an answer, [`CongressusError::Unreadable`]
    /// for one past a cap, and the error its status names.
    pub async fn send(&self, request: PendingRequest) -> Result<Answer, CongressusError> {
        let name = format!("congressus:gate:{}", self.vereniging);
        let turn = cache::lock(&name, LOCK_HOLD)
            .map_err(gate)?
            .block(LOCK_WAIT)
            .get(async || Ok(through(&name, request).await))
            .await;
        match turn {
            Ok(answer) => answer,
            Err(error) if error.is::<LockTimeout>() => Err(CongressusError::RateLimited(LOCK_WAIT.as_secs())),
            Err(error) => Err(gate(error)),
        }
    }
}

/// Waits for the vereniging's next turn, sends `request` and stores when the turn after may come.
async fn through(name: &str, request: PendingRequest) -> Result<Answer, CongressusError> {
    let next = format!("{name}:next");
    let now = laravel::now().timestamp().as_millisecond();
    let due: i64 = cache::get(&next).await.map_err(gate)?.unwrap_or(now);
    let wait = Duration::from_millis(u64::try_from(due.saturating_sub(now)).unwrap_or(0));
    if wait > MAX_SLEEP {
        return Err(CongressusError::RateLimited(wait.as_secs().saturating_add(1)));
    }
    if !wait.is_zero() {
        task::sleep(wait).await;
    }
    let sent = API.send::<CongressusError>(request).await;
    let gap = match &sent {
        Ok(answer) if answer.status.as_u16() == 429 => Duration::from_secs(retry_after(answer)),
        Ok(answer) => gap(
            answer.header("x-ratelimit-remaining"),
            answer.header("x-ratelimit-limit"),
            answer.header("x-ratelimit-reset"),
            laravel::now().timestamp().as_second(),
        ),
        Err(_) => MIN_GAP,
    };
    let after = laravel::now()
        .timestamp()
        .as_millisecond()
        .saturating_add(i64::try_from(gap.as_millis()).unwrap_or(i64::MAX));
    cache::put(&next, after, SignedDuration::from_hours(1))
        .await
        .map_err(gate)?;
    let response = sent?;
    if response.successful() {
        return Ok(response);
    }

    Err(refusal(&response))
}

// NOTE: Congressus API v30, "Rate limiting": a 429 carries `Retry-After` in seconds; one without it
// waits a minute, the length of the shorter window.
fn retry_after(response: &Answer) -> u64 {
    response
        .header("retry-after")
        .and_then(|seconds| seconds.trim().parse().ok())
        .unwrap_or(60)
}

fn gate(error: laravel::Error) -> CongressusError {
    CongressusError::Gate(error.into())
}

/// The least time before the next request, from the rate-limit headers of the last answer and the
/// current time in seconds since the epoch: [`MIN_GAP`], or the time left in the window spread over
/// the requests left once fewer than [`SLOW_BELOW_PERCENT`] remain.
// NOTE: Congressus API v30, "Rate limiting": every answer carries `X-RateLimit-Limit`,
// `X-RateLimit-Remaining` and `X-RateLimit-Reset` (UTC seconds since the epoch), "so you can slow
// down before you reach the limit", and "spreading requests evenly gets the most out of it".
#[must_use]
pub fn gap(remaining: Option<&str>, limit: Option<&str>, reset: Option<&str>, now: i64) -> Duration {
    let number = |value: Option<&str>| value.and_then(|value| value.trim().parse::<u64>().ok());
    let (Some(remaining), Some(limit)) = (number(remaining), number(limit)) else {
        return MIN_GAP;
    };
    if limit == 0 || remaining.saturating_mul(100) >= limit.saturating_mul(SLOW_BELOW_PERCENT) {
        return MIN_GAP;
    }
    let left = reset
        .and_then(|reset| reset.trim().parse::<i64>().ok())
        .map_or(60, |reset| u64::try_from(reset.saturating_sub(now)).unwrap_or(0));
    let spread = Duration::from_millis(left.saturating_mul(1000) / remaining.max(1));

    spread.max(MIN_GAP)
}

/// The night window the daily reads run in: from 01:00 Europe/Amsterdam, this many minutes.
const NIGHT_MINUTES: i64 = 300;

/// The minute after 01:00 Europe/Amsterdam, from 0 to 299, at which the daily read of
/// `vereniging` starts, the same every night.
// NOTE: decided on #1054 (owner, 2026-12-19): the daily reads spread over 01:00 to 06:00 by a
// hash of the vereniging id, so the verenigingen never all ask Congressus at once.
#[must_use]
pub fn night_slot(vereniging: VerenigingId) -> i64 {
    // SplitMix64's finaliser, so neighbouring ids land far apart.
    let mut mixed = i64::from(vereniging)
        .cast_unsigned()
        .wrapping_add(0x9E37_79B9_7F4A_7C15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    mixed ^= mixed >> 31;

    i64::try_from(mixed % NIGHT_MINUTES.cast_unsigned()).unwrap_or(0)
}

/// How many minutes from now the daily read of `vereniging` is due, when it is due within the
/// hour that starts now; `None` otherwise. An hourly scheduler entry asks this.
///
/// # Errors
///
/// Returns the error of a clock without the Europe/Amsterdam zone.
pub fn due_within_the_hour(vereniging: VerenigingId) -> laravel::Result<Option<i64>> {
    let now = laravel::now().in_tz("Europe/Amsterdam")?;
    let minute = (i64::from(now.hour()) - 1) * 60 + i64::from(now.minute());
    let wait = night_slot(vereniging) - minute;

    Ok((0..60).contains(&wait).then_some(wait))
}

/// Seconds to add to a wait, from 0 to [`MAX_JITTER_SECONDS`].
#[must_use]
pub fn jitter() -> u64 {
    let draw = laravel::str::uuid().as_u128() % u128::from(MAX_JITTER_SECONDS + 1);
    u64::try_from(draw).unwrap_or(0)
}

/// The wait before attempt `number` after an outage: one minute, doubling per attempt up to 16
/// minutes, plus [`jitter`].
#[must_use]
pub fn backoff(number: u32) -> u64 {
    60_u64
        .saturating_mul(1_u64 << number.saturating_sub(1).min(4))
        .saturating_add(jitter())
}

/// Job middleware for every job that calls Congressus: a rate limit releases the job until
/// `Retry-After` plus [`jitter`], an outage releases it after [`backoff`]; any other error fails
/// the attempt.
// NOTE: Congressus API v30, "Rate limiting": over the limit the API answers `429` with
// `Retry-After` in seconds; the jitter keeps the jobs of many verenigingen from returning at once.
#[middleware]
pub async fn polite(attempt: &Attempt, next: Next) -> laravel::Result<()> {
    let Err(error) = next.run().await else {
        return Ok(());
    };
    let wait = match error.downcast_ref::<CongressusError>() {
        Some(CongressusError::RateLimited(seconds)) => seconds.saturating_add(jitter()),
        Some(CongressusError::Unreachable(_) | CongressusError::Unreadable) => backoff(attempt.number()),
        Some(CongressusError::Failed(status)) if *status >= 500 => backoff(attempt.number()),
        _ => return Err(error),
    };
    tracing::warn!(error = %error, wait, "a Congressus job waits before its next attempt");
    attempt.release(SignedDuration::from_secs(i64::try_from(wait)?));

    Ok(())
}

fn refusal(response: &Answer) -> CongressusError {
    match response.status.as_u16() {
        // NOTE: Congressus API v30, "Authentication" and the changelog of 2026-11-05: past its
        // "Valid until" date a key gets `401` with "Your token has expired".
        401 if response.text().contains("Your token has expired") => CongressusError::Expired,
        429 => CongressusError::RateLimited(retry_after(response)),
        status @ (401 | 403) => CongressusError::Refused(status),
        status => CongressusError::Failed(status),
    }
}
