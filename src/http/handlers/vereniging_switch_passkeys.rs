// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The passkey prompt of a switch to another vereniging, for an account that signs in with one.

use laravel::auth::Auth;
use laravel::container::Inject;
use laravel::http::RequestId;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use webauthn_rs::prelude::{PasskeyAuthentication, PublicKeyCredential, Webauthn};

use crate::http::handlers::vereniging_switches::{TARGET, Target};
use crate::http::handlers::{home, passkey_sign_in};
use crate::models::{Challenge, Passkey, PasskeyError, User, Vereniging};

const CEREMONY: &str = "vereniging_switch_passkey";

/// The challenge a switch's passkey prompt answers, with the account it signs in to.
#[derive(Serialize, Deserialize)]
struct Ceremony {
    target: Target,
    state: Challenge<PasskeyAuthentication>,
}

/// Asks for a passkey of the account the switch goes to; the browser offers that account's own
/// passkeys only, since the address's other accounts carry the same name.
pub async fn show(webauthn: Inject<Webauthn>, session: Session) -> laravel::Result<Response> {
    let Some(target) = session.get::<Target>(TARGET) else {
        return Ok(redirect!(home::show).into_response());
    };
    let (vereniging, options, state) = target
        .vereniging
        .scope(async || {
            let user = User::find_or_fail(target.user).await?;
            let (options, state) = Passkey::start_switch(&webauthn, &user).await?;

            Ok((Vereniging::find_or_fail(target.vereniging).await?.name, options, state))
        })
        .await?;
    session.put(
        CEREMONY,
        Ceremony {
            target,
            state: Challenge::new(state),
        },
    );
    let page: Page = inertia::render(
        "Auth/Passkey",
        props! {
            vereniging => vereniging,
            options => options,
            action => "/vereniging-switches/passkey",
            back => "/home",
        },
    );

    Ok(page.into_response())
}

/// Signs in to the account the switch goes to with one of its own passkeys.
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
    let (Some(answer), Some(Ceremony { target, state })) =
        (passkey_sign_in::answer::<PublicKeyCredential>(&request), ceremony)
    else {
        laravel::validation::invalid!(credential => "passkey");
    };
    let state = state.fresh()?;
    let outcome = target
        .vereniging
        .scope(async || {
            let user = User::find_or_fail(target.user).await?;
            let due = Passkey::switch_in(&webauthn, &user, &answer, &state).await?;

            Ok(due.map(|due| (user, due)))
        })
        .await
        .and_then(|admitted| admitted.ok_or_else(|| PasskeyError::NotDeviceBound.into()));

    passkey_sign_in::finish(outcome, Some(target.vereniging), &auth, &session, &request, &request_id).await
}
