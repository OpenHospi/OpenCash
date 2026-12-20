// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authenticated;
use laravel::container::Inject;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;
use webauthn_rs::prelude::Webauthn;

use crate::http::handlers::account_passkeys::platform;
use crate::http::handlers::issuer_sign_in;
use crate::http::handlers::other_sessions::Ceremony;
use crate::http::middleware::IDLE;
use crate::models::{Issuer, Passkey, User, UserSession};

/// Shows where the user is signed in: per session the browser and platform its last request
/// reported, when that was, and which one is this; never the network address or a place. With the
/// sessions comes the fresh sign-in that ending the others asks: a passkey challenge, or for a
/// user without a passkey whether the issuer's sign-in again is still fresh.
// NOTE: decision on #1091 (owner, 2026-12-20); ASVS 5.0 7.5.2: the user views the active sessions.
// A place would need a geolocation processor, as the unknown-device notice says.
pub async fn index(
    webauthn: Inject<Webauthn>,
    Authenticated(user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Page> {
    let here = session.id();
    let sessions: Vec<_> = UserSession::of(&user, IDLE)
        .await?
        .into_iter()
        .map(|row| {
            let agent = row.user_agent.as_deref().unwrap_or_default();
            json!({
                "platform": platform(agent),
                "browser": browser(agent),
                "lastActive": row.last_activity,
                "current": row.id == here,
            })
        })
        .collect();

    let held: Vec<_> = Passkey::of(&user)
        .await?
        .into_iter()
        .map(|(_, credential)| credential)
        .collect();
    let confirm = if held.is_empty() {
        None
    } else {
        let (options, confirm) = Passkey::start_confirming(&webauthn, &held)?;
        Ceremony::put(&session, confirm);
        Some(options)
    };

    let issuer =
        held.is_empty() && user.issuer_subject_index.is_some() && Issuer::of(user.vereniging_id).await?.is_some();
    let reauthenticated = issuer && issuer_sign_in::holds_reauthentication(&session, user.id, issuer_sign_in::FRESH);

    Ok(inertia::render(
        "Account/Sessies",
        props! { sessions, confirm, issuer, reauthenticated },
    ))
}

/// Names the browser a `User-Agent` header reports, if it names a common one. Edge and Opera
/// report Chrome, and Chrome reports Safari, so the more specific token goes first.
fn browser(agent: &str) -> Option<&'static str> {
    [
        ("Edg/", "Edge"),
        ("OPR/", "Opera"),
        ("Firefox/", "Firefox"),
        ("FxiOS/", "Firefox"),
        ("CriOS/", "Chrome"),
        ("Chrome/", "Chrome"),
        ("Safari/", "Safari"),
    ]
    .into_iter()
    .find_map(|(token, name)| agent.contains(token).then_some(name))
}
