// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authenticated;
use laravel::container::Inject;
use laravel::http::RequestId;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use webauthn_rs::prelude::{PasskeyAuthentication, PublicKeyCredential, Webauthn};

use crate::http::handlers::account_passkeys::{refusal, refused};
use crate::http::handlers::passkey_sign_in::answer;
use crate::http::handlers::recovery_codes::{self, RECOVERY_CODES};
use crate::models::CHALLENGE_LIFETIME;
use crate::models::{Passkey, User};

const CEREMONY: &str = "recovery_code_sets";

/// The challenge of the fresh sign-in a new set of recovery codes asks.
#[derive(Serialize, Deserialize)]
struct Ceremony {
    confirm: PasskeyAuthentication,
    issued: Timestamp,
}

/// The answer to the page's sign-in challenge, as `PublicKeyCredential.toJSON()` gives it.
#[derive(Deserialize)]
struct Renewal {
    confirmation: PublicKeyCredential,
}

/// Shows how many of the user's recovery codes are left, with the challenge to sign in afresh
/// before a new set; a user without a passkey has no codes and gets no challenge.
pub async fn index(
    webauthn: Inject<Webauthn>,
    Authenticated(user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Page> {
    let held: Vec<_> = Passkey::of(&user)
        .await?
        .into_iter()
        .map(|(_, credential)| credential)
        .collect();
    let confirm = if held.is_empty() {
        None
    } else {
        let (options, confirm) = Passkey::start_confirming(&webauthn, &held)?;
        session.put(
            CEREMONY,
            Ceremony {
                confirm,
                issued: laravel::now().timestamp(),
            },
        );
        Some(options)
    };
    let (left, total) = Passkey::recovery_codes_left(&user).await?;

    Ok(inertia::render("Account/Herstelcodes", props! { left, total, confirm }))
}

/// Replaces the user's recovery codes after a fresh passkey sign-in and shows the new set once.
// NOTE: decision on #1091 (owner, 2026-12-20); ASVS 5.0 7.5.1: a new set of codes asks a fresh
// sign-in, checked in the same request as the change.
pub async fn store(
    webauthn: Inject<Webauthn>,
    Authenticated(user): Authenticated<User>,
    session: Session,
    request_id: RequestId,
    request: Request,
) -> laravel::Result<Redirect> {
    let ceremony = session
        .pull::<Ceremony>(CEREMONY)
        .filter(|ceremony| laravel::now().timestamp().duration_since(ceremony.issued) < CHALLENGE_LIFETIME);
    let (Some(body), Some(ceremony)) = (answer::<Renewal>(&request), ceremony) else {
        return refused(&user, &request_id);
    };
    if let Err(error) = Passkey::confirm(&webauthn, &user, &body.confirmation, &ceremony.confirm).await {
        return refusal(error, &user, &request_id);
    }
    session.regenerate()?;
    let codes = Passkey::renew_recovery_codes(&user).await?;
    session.put(RECOVERY_CODES, codes);

    Ok(redirect!(recovery_codes::show))
}
