// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The VIES check of a btw-id. Its answer warns and never blocks (docs/ARCHITECTURE.md 4.7).

use std::time::Duration;

use laravel::http::client;
use serde::Serialize;
use serde_json::{Value, json};

use crate::config::services::Vies;
use crate::outbound;

/// What VIES said about a btw-id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ViesAnswer {
    Valid,
    Invalid,
    /// VIES or the member state did not answer in time, or answered with an error.
    Unreachable,
}

/// How long the check waits for VIES, which asks the member state's own register.
const TIMEOUT: Duration = Duration::from_secs(10);
/// The most an answer of VIES may hold; a check's answer is under a kilobyte.
const MAX_BYTES: usize = 64 * 1024;

/// Asks VIES whether `btw_id`, `NL` and the rest, is a valid btw-id.
// NOTE: VIES "Vies on-the-Web Endpoint" 1.0.0, `POST /check-vat-number` with `countryCode` and
// `vatNumber`, answered with `valid`; an error is a `CommonResponse` without it, which says nothing
// about the number (docs/ARCHITECTURE.md 4.7: never "ongeldig" on an outage).
pub async fn check(vies: &Vies, btw_id: &str) -> ViesAnswer {
    let Some((country, number)) = btw_id.split_at_checked(2) else {
        return ViesAnswer::Unreachable;
    };
    let request = client::post(format!("{}/check-vat-number", vies.url.trim_end_matches('/')))
        .json(json!({ "countryCode": country, "vatNumber": number }));
    let Ok(response) = outbound::read(request, MAX_BYTES, TIMEOUT).await else {
        return ViesAnswer::Unreachable;
    };
    if !response.successful() {
        return ViesAnswer::Unreachable;
    }
    match response.json::<Value>().map(|answer| answer["valid"].as_bool()) {
        Ok(Some(true)) => ViesAnswer::Valid,
        Ok(Some(false)) => ViesAnswer::Invalid,
        _ => ViesAnswer::Unreachable,
    }
}
