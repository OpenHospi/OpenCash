// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The webhooks OpenCash registers in a Congressus administration, and the signature of their
//! calls (Congressus API v30 OpenAPI, "Webhooks").

use serde::Deserialize;
use serde_json::json;

use super::{Congressus, CongressusError};

/// The events OpenCash listens to: every change of a member or a group membership.
pub const SIGNALS: [&str; 2] = ["member", "group_membership"];

/// The most seconds a signed call may lie from now.
// NOTE: Congressus API v30, "Verifying signatures": `abs(time() - timestamp) < 300`.
const TOLERANCE: i64 = 300;

/// A webhook Congressus created, with the secret it signs every call with.
#[derive(Debug, Deserialize)]
pub struct Webhook {
    pub id: i64,
    #[serde(default)]
    pub signing_secret: Option<String>,
}

impl Congressus {
    /// Registers `url` for `signal`.
    ///
    /// # Errors
    ///
    /// Returns a [`CongressusError`] when Congressus refuses, does not answer or sends no webhook.
    // NOTE: Congressus API v30 OpenAPI, `POST /v30/webhooks`: Congressus calls `url` once before
    // it answers, and a new webhook gets its `signing_secret` in the answer.
    pub async fn create_webhook(&self, url: &str, signal: &str) -> Result<Webhook, CongressusError> {
        let response = self
            .send(
                self.api()
                    .post("/webhooks")
                    .json(json!({ "url": url, "signal": signal })),
            )
            .await?;

        serde_json::from_str(&response.text()).map_err(|_| CongressusError::Unreadable)
    }

    /// Deletes the webhook `id`; one Congressus no longer knows is gone already.
    ///
    /// # Errors
    ///
    /// Returns a [`CongressusError`] when Congressus refuses or does not answer.
    // NOTE: Congressus API v30 OpenAPI, `DELETE /v30/webhooks/{obj_id}`.
    pub async fn delete_webhook(&self, id: i64) -> Result<(), CongressusError> {
        match self.send(self.api().delete(format!("/webhooks/{id}"))).await {
            Ok(_) | Err(CongressusError::Failed(404)) => Ok(()),
            Err(error) => Err(error),
        }
    }
}

/// Says whether `signature` signs `<timestamp>.<body>` with `secret`, and `timestamp` lies
/// within five minutes of `now`, both in Unix seconds.
// NOTE: Congressus API v30, "Verifying signatures": `sha256=` and the hex HMAC-SHA256 of the
// timestamp, a dot and the raw body, compared in constant time.
#[must_use]
pub fn signed(secret: &[u8], timestamp: &str, signature: &str, body: &[u8], now: i64) -> bool {
    let Ok(at) = timestamp.parse::<i64>() else {
        return false;
    };
    if now.abs_diff(at) >= TOLERANCE.unsigned_abs() {
        return false;
    }
    let Some(given) = signature.strip_prefix("sha256=") else {
        return false;
    };
    let key = aws_lc_rs::hmac::Key::new(aws_lc_rs::hmac::HMAC_SHA256, secret);
    let mut context = aws_lc_rs::hmac::Context::with_key(&key);
    context.update(timestamp.as_bytes());
    context.update(b".");
    context.update(body);
    let expected = hex(context.sign().as_ref());

    aws_lc_rs::constant_time::verify_slices_are_equal(given.to_ascii_lowercase().as_bytes(), expected.as_bytes())
        .is_ok()
}

/// The most members a call may name for OpenCash to read them one by one; a call naming more
/// starts the full member sync, which reads a page of members per request.
pub const ONE_BY_ONE: usize = 10;

/// Returns the ids of the resources a signed call names, when it names between one and
/// [`ONE_BY_ONE`].
// NOTE: Congressus API v30, "Webhooks", "Payload": `data` lists the complete resources that
// triggered the call. Only the ids are used: OpenCash reads each resource from the API.
#[must_use]
pub fn named(body: &[u8]) -> Option<Vec<i64>> {
    #[derive(Deserialize)]
    struct Call {
        data: Vec<Named>,
    }
    #[derive(Deserialize)]
    struct Named {
        id: i64,
    }

    let call: Call = serde_json::from_slice(body).ok()?;
    let mut ids: Vec<i64> = call.data.into_iter().map(|named| named.id).collect();
    ids.sort_unstable();
    ids.dedup();

    (1..=ONE_BY_ONE).contains(&ids.len()).then_some(ids)
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;

    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}
