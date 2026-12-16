// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use aws_lc_rs::digest::{SHA256, digest};
use laravel::http::middleware::Throttle;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::config::sign_in::SignInLimits;

/// Limits the sign-in requests of each session and of each client address, with a `429` and
/// `Retry-After` past the limit.
// NOTE: ASVS 5.0 2.4.1 and 6.3.1: anti-automation on sign-in. A client without a session cookie
// gets a new session each time, so the limit per address holds as well.
#[middleware]
pub async fn throttle_sign_in(session: Session, request: Request, next: Next) -> laravel::Result<Response> {
    let config = laravel::config();
    let limits = config.section::<SignInLimits>();
    // The cache keeps the key, so it holds a hash of the session id, never the id.
    let session_hash: String = digest(&SHA256, session.id().as_bytes())
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    rate_limit::attempt(
        &format!("sign-in|session:{session_hash}"),
        Limit::per_minute(limits.per_session),
    )
    .await??;

    Throttle::per_minute(limits.per_address)
        .bucket("sign-in")
        .handle(request, next)
        .await
}
