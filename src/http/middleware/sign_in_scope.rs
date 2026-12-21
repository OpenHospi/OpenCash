// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Auth;
use laravel::http::{Method, Next, middleware};
use laravel::prelude::*;
use laravel::time::{RoundMode, SignedDuration, SignedDurationRound, Timestamp, Unit};
use laravel::validation::InvalidInput;
use serde::{Deserialize, Serialize};

use crate::models::decision::SuspensionError;
use crate::models::{
    BoekjaarId, CHOSEN_BOEKJAAR, LeaveError, ONE_FACTOR, SESSION_LIFETIME, SecondFactor, User, UserId, Vereniging,
    VerenigingId, VerenigingStatus, today,
};

/// How long a signed-in session may sit idle.
// NOTE: ASVS 5.0 7.3.1; OWASP Session Management Cheat Sheet, "Session Expiration": 15 to 30 minutes
// for low-risk and 2 to 5 for high-value applications. Decided by the owner on #66 (2026-12-16).
pub(crate) const IDLE: SignedDuration = SignedDuration::from_mins(30);

pub(super) const SIGNED_IN: &str = "signed_in";

/// The boekjaar a link opens.
#[laravel::query]
struct Choice {
    boekjaar: Option<BoekjaarId>,
}

const HARDWARE_KEY_DUE: &str = "hardware_key_due";

const PROOFS: &str = "sign_in_proofs";

/// The pages a user who must add a passkey that cannot be backed up can still reach.
const OPEN_WHILE_DUE: [&str; 7] = [
    "account/passkeys",
    "account/passkeys/*",
    "account/sessies",
    "recovery-codes",
    "sessions",
    "sessions/*",
    "language",
];

/// What a user still changes in a vereniging that reads only: the own sessions and language.
const STILL_WRITABLE: [&str; 6] = [
    "/sign-in",
    "/vereniging-switches",
    "/vereniging-switches/passkey",
    "/sessions",
    "/sessions/others",
    "/language",
];

/// What a user still removes in a vereniging that reads only: access is always reduced (#1223).
const STILL_REMOVABLE: [&str; 2] = ["integrations/mcp", "mcp-grants/*"];

/// Returns why nothing changes any more in the vereniging: it is past its end date or its
/// vereffening, or the stichting suspended it.
// NOTE: verwerkersovereenkomst art. 15 lid 4, lid 8 and art. 17 lid 3: everything stays readable
// and the export downloads, but nothing changes.
async fn read_only(vereniging: VerenigingId) -> laravel::Result<Option<laravel::Error>> {
    let vereniging = Vereniging::find_or_fail(vereniging).await?;
    let today = today()?;

    Ok(if vereniging.read_only_from().is_some_and(|from| from <= today) {
        Some(LeaveError::ReadOnly.into())
    } else if vereniging.status == VerenigingStatus::Suspended {
        Some(SuspensionError::Suspended.into())
    } else {
        None
    })
}

/// The session's record of a sign-in: the vereniging every request runs in, and when.
#[derive(Serialize, Deserialize)]
pub struct SignedIn {
    pub vereniging: VerenigingId,
    pub at: Timestamp,
    pub seen: Timestamp,
}

impl SignedIn {
    /// Records in the session that its user signed in to a vereniging now, with a passkey or an
    /// issuer sign-in of more than one factor.
    pub fn start(session: &Session, vereniging: VerenigingId) {
        let now = laravel::now().timestamp();
        session.forget(ONE_FACTOR);
        session.forget(HARDWARE_KEY_DUE);
        session.put(
            SIGNED_IN,
            Self {
                vereniging,
                at: now,
                seen: now,
            },
        );
    }

    /// Records in the session that `user` signed in to a vereniging now with one factor, which
    /// reaches only what a member without a role reaches.
    // NOTE: ASVS 5.0 6.3.3 relaxation and 6.8.4 (owner, 2026-12-15; ARCHITECTURE 4.4): one factor
    // submits and reads only the own declaraties.
    pub fn start_one_factor(session: &Session, vereniging: VerenigingId, user: UserId) {
        Self::start(session, vereniging);
        session.put(ONE_FACTOR, user);
    }

    /// Records whether the user must add a passkey that cannot be backed up before anything else.
    // NOTE: decision on #444 (2026-12-17): a role holder who signs in with a passkey that can be
    // backed up, while the vereniging requires one that cannot, adds one first.
    pub fn hardware_key_due(session: &Session, due: bool) {
        session.put(HARDWARE_KEY_DUE, due);
    }

    /// Tells whether the session's user signed in to its vereniging within the last `within`.
    pub fn recent(session: &Session, within: SignedDuration) -> bool {
        session
            .get::<Self>(SIGNED_IN)
            .is_some_and(|signed_in| laravel::now().timestamp().duration_since(signed_in.at) < within)
    }

    /// Tells whether the user must add a passkey that cannot be backed up before anything else.
    pub fn is_hardware_key_due(session: &Session) -> bool {
        session.get::<bool>(HARDWARE_KEY_DUE) == Some(true)
    }

    /// Keeps the session's sign-in of `user` while it switches to another vereniging, so switching
    /// back asks no new sign-in.
    pub fn keep(session: &Session, user: UserId) {
        let Some(current) = session.get::<Self>(SIGNED_IN) else {
            return;
        };
        let mut proofs = session.get::<Vec<Proof>>(PROOFS).unwrap_or_default();
        proofs.retain(|proof| proof.vereniging != current.vereniging);
        proofs.push(Proof {
            vereniging: current.vereniging,
            user,
            at: current.at,
            one_factor: session.get::<UserId>(ONE_FACTOR).is_some(),
            hardware_key_due: Self::is_hardware_key_due(session),
        });
        session.put(PROOFS, proofs);
    }

    /// Takes the session back to the sign-in of `user` in `vereniging` it kept, with its start and
    /// its strength, or returns `false` when it kept none.
    // NOTE: ASVS 5.0 7.3.2: the kept start still counts, so the session's absolute timeout holds
    // across switches; `holds` checks it and an ended session on the next request.
    pub fn resume(session: &Session, vereniging: VerenigingId, user: UserId) -> bool {
        let proofs = session.get::<Vec<Proof>>(PROOFS).unwrap_or_default();
        let Some(proof) = proofs
            .into_iter()
            .find(|proof| proof.vereniging == vereniging && proof.user == user)
        else {
            return false;
        };
        session.put(
            SIGNED_IN,
            Self {
                vereniging,
                at: proof.at,
                seen: laravel::now().timestamp(),
            },
        );
        if proof.one_factor {
            session.put(ONE_FACTOR, user);
        } else {
            session.forget(ONE_FACTOR);
        }
        Self::hardware_key_due(session, proof.hardware_key_due);

        true
    }

    /// Returns how long until this sign-in ends if its session stays idle from `now`.
    fn ends_in(&self, now: Timestamp) -> SignedDuration {
        (IDLE - now.duration_since(self.seen)).min(SESSION_LIFETIME - now.duration_since(self.at))
    }

    /// Tells whether this sign-in still holds at `now`: within both timeouts, and not ended by its
    /// user since. Runs inside the vereniging's scope, where row-level security finds the user.
    async fn holds(&self, auth: &Auth<User>, now: Timestamp) -> laravel::Result<bool> {
        Ok(self.ends_in(now).is_positive()
            && auth
                .user()
                .await?
                .is_some_and(|user| user.sessions_ended_at.is_none_or(|ended| ended <= self.at)))
    }
}

/// A sign-in the session proved in a vereniging it switched away from.
#[derive(Serialize, Deserialize)]
struct Proof {
    vereniging: VerenigingId,
    user: UserId,
    at: Timestamp,
    one_factor: bool,
    hardware_key_due: bool,
}

/// Returns how many seconds, rounded up, the session's sign-in has left while it stays idle, or
/// `None` for a guest. The browser leaves its page when they run out.
///
/// # Errors
///
/// Returns the rounding's error, which a span of hours never reaches.
pub fn session_ends_in(session: &Session) -> laravel::Result<Option<i64>> {
    let Some(signed_in) = session.get::<SignedIn>(SIGNED_IN) else {
        return Ok(None);
    };
    // Rounded up, so a page that asks once its time ran out finds the sign-in over.
    let left = signed_in
        .ends_in(laravel::now().timestamp())
        .round(SignedDurationRound::new().smallest(Unit::Second).mode(RoundMode::Ceil))?;

    Ok(Some(left.as_secs()))
}

/// Tells whether the session's sign-in still holds, and signs a session that ended out, without
/// counting the question as activity.
///
/// # Errors
///
/// Returns the database's error.
// NOTE: ASVS 5.0 7.4.1: an ended session is invalidated at the backend. It does not renew `seen`,
// so a page that asks never keeps an idle session alive (ASVS 5.0 7.3.1).
pub async fn session_holds(auth: &Auth<User>, session: &Session) -> laravel::Result<bool> {
    let Some(signed_in) = session.get::<SignedIn>(SIGNED_IN) else {
        return Ok(false);
    };
    signed_in
        .vereniging
        .scope(async || {
            let holds = signed_in.holds(auth, laravel::now().timestamp()).await?;
            if !holds {
                auth.logout().await?;
            }
            Ok(holds)
        })
        .await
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
    if SignedIn::is_hardware_key_due(&session) && !OPEN_WHILE_DUE.iter().any(|path| request.resembles(path)) {
        return Ok(Redirect::to("/account/passkeys").into_response());
    }
    let now = laravel::now().timestamp();
    let mut failed = None;

    let result = signed_in
        .vereniging
        .scope(async || {
            if signed_in.holds(&auth, now).await? {
                session.put("signed_in.seen", now);
                if let Some(user) = session.get::<UserId>(ONE_FACTOR) {
                    laravel::context::add_hidden(ONE_FACTOR, user);
                }
                // A link that opens a given boekjaar sets the choice the top bar shows for the session.
                if let Some(boekjaar) = request.query::<Choice>().await?.boekjaar {
                    session.put(CHOSEN_BOEKJAAR, boekjaar);
                }
                if let Some(boekjaar) = session.get::<BoekjaarId>(CHOSEN_BOEKJAAR) {
                    laravel::context::add_hidden(CHOSEN_BOEKJAAR, boekjaar);
                }
            } else {
                auth.logout().await?;
            }

            let safe = request.method().is_safe();
            let reduces =
                request.method() == Method::DELETE && STILL_REMOVABLE.iter().any(|path| request.resembles(path));
            if !safe
                && !reduces
                && !STILL_WRITABLE.contains(&request.uri().path())
                && let Some(refusal) = read_only(signed_in.vereniging).await?
            {
                return Err(refusal);
            }
            let response = next.run(request).await;
            // NOTE: owner, 2026-12-18 (#57): a role page a one-factor role holder opens sends them to the
            // passkey instead of refusing.
            if safe
                && response.status() == StatusCode::FORBIDDEN
                && laravel::context::get_hidden::<UserId>(ONE_FACTOR).is_some()
                && let Some(user) = auth.user().await?
                && let Some(step) = SecondFactor::step(&user).await?
            {
                return Ok(Redirect::to(step).into_response());
            }
            // NOTE: laravel-rust 0.4 validation.md, "Displaying errors and old input": invalid input on a
            // web route is a 302 back, so its status alone would commit a write made before `invalid!`.
            // NOTE: Inertia protocol, "External redirects": a `409` with `X-Inertia-Location` is the
            // answer of a request that succeeded and leaves for another site.
            let leaves =
                response.status() == StatusCode::CONFLICT && response.headers().contains_key("x-inertia-location");
            let refused = (response.status().is_client_error() && !leaves)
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
