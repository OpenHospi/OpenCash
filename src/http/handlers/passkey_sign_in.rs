// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Auth;
use laravel::container::Inject;
use laravel::http::RequestId;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use webauthn_rs::prelude::{DiscoverableAuthentication, PublicKeyCredential, RequestChallengeResponse, Webauthn};

use crate::http::handlers::{home, sign_in_verenigingen};
use crate::http::middleware::SignedIn;
use crate::models::{
    Challenge, DEVICE_COOKIE, KnownDevice, Notice, Passkey, PasskeyError, SignInAccess, User, Vereniging, VerenigingId,
};

const CEREMONY: &str = "passkey_sign_in";

/// The vereniging the sign-in screen found the address at, whose passkeys the prompt asks for.
pub(crate) const VERENIGING: &str = "passkey_sign_in_vereniging";

/// A sign-in that waits for the authenticator: the challenge, and the vereniging of the address.
#[derive(Serialize, Deserialize)]
struct Ceremony {
    vereniging: Option<VerenigingId>,
    state: Challenge<DiscoverableAuthentication>,
}

/// Shows the passkey prompt with a new challenge, for the vereniging the sign-in screen found the
/// address at, or for any.
pub async fn show(webauthn: Inject<Webauthn>, session: Session) -> laravel::Result<Page> {
    let vereniging = match session.get::<VerenigingId>(VERENIGING) {
        Some(id) => Some(id.scope(async || Vereniging::find_or_fail(id).await).await?),
        None => None,
    };
    let options = challenge(&webauthn, &session, vereniging.as_ref().map(|vereniging| vereniging.id))?;

    Ok(inertia::render(
        "Auth/Passkey",
        props! {
            vereniging => vereniging.map(|vereniging| vereniging.name),
            recovery => "/recovery",
            options => options,
        },
    ))
}

/// Starts a passkey sign-in and keeps its challenge in the session, so `store` takes one answer to it.
pub(crate) fn challenge(
    webauthn: &Webauthn,
    session: &Session,
    vereniging: Option<VerenigingId>,
) -> laravel::Result<RequestChallengeResponse> {
    let (options, state) = Passkey::start_sign_in(webauthn)?;
    session.put(
        CEREMONY,
        Ceremony {
            vereniging,
            state: Challenge::new(state),
        },
    );

    Ok(options)
}

/// Signs the user in with the passkey the authenticator answered with.
///
/// The body is the authenticator's answer as `PublicKeyCredential.toJSON()` gives it. The challenge
/// is used once: a second answer to it is refused.
pub async fn store(
    webauthn: Inject<Webauthn>,
    auth: Auth<User>,
    session: Session,
    request_id: RequestId,
    request: Request,
) -> laravel::Result<Redirect> {
    let ceremony = session.pull::<Ceremony>(CEREMONY);
    let (Some(answer), Some(ceremony)) = (answer::<PublicKeyCredential>(&request), ceremony) else {
        laravel::validation::invalid!(credential => "passkey");
    };

    let vereniging = ceremony.vereniging;
    let outcome = Passkey::sign_in(&webauthn, &answer, ceremony.state.fresh()?, vereniging).await;

    finish(outcome, vereniging, &auth, &session, &request, &request_id).await
}

/// Signs in the user a passkey sign-in admitted, with whether a hardware key is due, or answers its
/// refusal; `vereniging` is the vereniging the ceremony was bound to.
pub(crate) async fn finish(
    outcome: laravel::Result<(User, bool)>,
    vereniging: Option<VerenigingId>,
    auth: &Auth<User>,
    session: &Session,
    request: &Request,
    request_id: &RequestId,
) -> laravel::Result<Redirect> {
    match outcome {
        Ok((user, due)) => {
            // NOTE: decision on #995 (owner, 2026-12-19): a member whose access ended signs in with
            // no factor, a passkey included; ASVS 5.0 16.3.1: the refusal is logged with ids only.
            // NOTE: decision on #1350 (owner, 2026-12-21): where the issuer's word decides, its refusal
            // or its silence past the confirmation time refuses the passkey too (ASVS 5.0 7.4.2).
            let access = user.vereniging_id.scope(async || user.access().await).await?;
            if access != SignInAccess::Admitted {
                tracing::info!(request = %request_id, vereniging = %user.vereniging_id, ?access, "a passkey sign-in of a member without access was refused");
                match access {
                    SignInAccess::Withdrawn => laravel::validation::invalid!(credential => "issuerWithdrawn"),
                    SignInAccess::Unconfirmed => laravel::validation::invalid!(credential => "issuerConfirm"),
                    _ => laravel::validation::invalid!(credential => "noAccess"),
                }
            }
            auth.login(&user).await?;
            SignedIn::start(session, user.vereniging_id);
            SignedIn::hardware_key_due(session, due);
            let device = KnownDevice::signed_in(&user, request.cookie(DEVICE_COOKIE), Notice::Send).await?;

            Ok(Redirect::intended(home::show, ())
                .with_cookie(device)
                .with_cookie(sign_in_verenigingen::remember(user.vereniging_id)))
        }
        Err(error) if matches!(error.downcast_ref(), Some(PasskeyError::NotDeviceBound)) => {
            laravel::validation::invalid!(credential => "hardwareKey");
        }
        Err(error) if error.status() == 422 => {
            // NOTE: ASVS 5.0 16.3.1: a failed sign-in is logged, with ids only.
            tracing::info!(request = %request_id, vereniging = ?vereniging.map(i64::from), "a passkey sign-in was refused");
            // NOTE: WebAuthn Level 3, 5.1.10.2: the browser hears of an unknown credential id, so
            // it can call signalUnknownCredential and the authenticator stops offering it.
            if matches!(error.downcast_ref(), Some(PasskeyError::Unknown)) {
                laravel::validation::invalid!(credential => "passkeyUnknown");
            }
            laravel::validation::invalid!(credential => "passkey");
        }
        Err(error) => Err(error),
    }
}

/// Reads the authenticator's answer from the body, or `None` when the body is no such answer.
///
/// The framework's `request.json()` cannot decode the webauthn-rs types, so the body goes through
/// `serde_json::Value`. A malformed body gets the refusal of a wrong passkey.
pub(crate) fn answer<T: DeserializeOwned>(request: &Request) -> Option<T> {
    serde_json::from_value(request.json::<serde_json::Value>().ok()?).ok()
}
