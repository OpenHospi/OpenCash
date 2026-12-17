// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Auth;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::time::{SignedDuration, Timestamp};
use laravel::validation::InvalidInput;
use serde::{Deserialize, Serialize};

use crate::models::{User, VerenigingId};

/// How long a signed-in session may sit idle.
// NOTE: ASVS 5.0 7.3.1; OWASP Session Management Cheat Sheet, "Session Expiration": 15 to 30 minutes
// for low-risk and 2 to 5 for high-value applications. Decided by the owner on #66 (2026-12-16).
const IDLE: SignedDuration = SignedDuration::from_mins(30);

/// How long a signed-in session lasts at most.
// NOTE: ASVS 5.0 7.3.2; the cheat sheet gives 4 to 8 hours for a working day. Decided on #66.
const ABSOLUTE: SignedDuration = SignedDuration::from_hours(8);

const SIGNED_IN: &str = "signed_in";

/// The session's record of a sign-in: the vereniging every request runs in, and when.
#[derive(Serialize, Deserialize)]
pub struct SignedIn {
    pub vereniging: VerenigingId,
    pub at: Timestamp,
    pub seen: Timestamp,
}

impl SignedIn {
    /// Records in the session that its user signed in to a vereniging now.
    pub fn start(session: &Session, vereniging: VerenigingId) {
        let now = laravel::now().timestamp();
        session.put(
            SIGNED_IN,
            Self {
                vereniging,
                at: now,
                seen: now,
            },
        );
    }
}

/// Runs a signed-in request inside the vereniging its session names, under row-level security, and
/// ends a session that sat idle too long, lasted too long or that its user ended.
///
/// A response with an error status, or one the error handler rendered from a failed validation (a
/// redirect back with the errors), rolls the request's writes back.
#[middleware]
pub async fn scope_to_vereniging(
    auth: Auth<User>,
    session: Session,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let Some(signed_in) = session.get::<SignedIn>(SIGNED_IN) else {
        return Ok(next.run(request).await);
    };
    let now = laravel::now().timestamp();
    let mut failed = None;

    let result = signed_in
        .vereniging
        .scope(async || {
            let current = now.duration_since(signed_in.seen) < IDLE
                && now.duration_since(signed_in.at) < ABSOLUTE
                && auth
                    .user()
                    .await?
                    .is_some_and(|user| user.sessions_ended_at.is_none_or(|ended| ended <= signed_in.at));
            if current {
                session.put("signed_in.seen", now);
            } else {
                auth.logout().await?;
            }

            let response = next.run(request).await;
            // NOTE: laravel-rust 0.4 validation.md, "Displaying errors and old input": invalid input on a
            // web route is a 302 back, so its status alone would commit a write made before `invalid!`.
            let refused = response.status().is_client_error()
                || response.status().is_server_error()
                || response.error().is_some_and(|error| error.is::<InvalidInput>());
            if refused {
                failed = Some(response);
                return Err(laravel::abort(500));
            }

            Ok(response)
        })
        .await;

    failed.map_or(result, Ok)
}
