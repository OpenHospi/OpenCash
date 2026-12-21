// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The second factor a role holder adds with a passkey after a sign-in through the issuer that
//! proved one factor (docs/ARCHITECTURE.md 4.4).

use laravel::auth::Authenticated;
use laravel::container::Inject;
use laravel::http::RequestId;
use laravel::inertia::{self, Inertia, props};
use laravel::prelude::*;
use webauthn_rs::prelude::{PasskeyAuthentication, PublicKeyCredential, Webauthn};

use crate::http::handlers::home;
use crate::http::handlers::passkey_sign_in::answer;
use crate::http::middleware::SignedIn;
use crate::models::ONE_FACTOR;
use crate::models::{Challenge, SecondFactor, User, UserId, Vereniging};

const CEREMONY: &str = "second_factor";

/// Tells whether the session's sign-in proved one factor for `user`.
fn one_factor(session: &Session, user: &User) -> bool {
    session.get::<UserId>(ONE_FACTOR) == Some(user.id)
}

/// Asks the passkey of a role holder whose sign-in proved one factor; anyone else goes home.
pub async fn show(
    webauthn: Inject<Webauthn>,
    Authenticated(user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Response> {
    if !one_factor(&session, &user) || !SecondFactor::asked_of(&user).await? {
        return Ok(redirect!(home::show).into_response());
    }
    let (options, state) = SecondFactor::start(&webauthn, &user).await?;
    session.put(CEREMONY, Challenge::new(state));
    let vereniging = Vereniging::find_or_fail(user.vereniging_id).await?;

    Ok(inertia::render(
        "Auth/Passkey",
        props! {
            vereniging => vereniging.name,
            options => options,
            action => "/sign-in/second-factor",
        },
    )
    .into_response())
}

/// Checks the passkey and lets the session reach the user's role; a refusal tells the user.
///
/// A refusal answers with a redirect, not an error, so its audit record and notice commit.
pub async fn store(
    webauthn: Inject<Webauthn>,
    Authenticated(user): Authenticated<User>,
    session: Session,
    inertia: Inertia,
    request_id: RequestId,
    request: Request,
) -> laravel::Result<Redirect> {
    let ceremony = session.pull::<Challenge<PasskeyAuthentication>>(CEREMONY);
    let (true, Some(answer), Some(state)) = (
        one_factor(&session, &user),
        answer::<PublicKeyCredential>(&request),
        ceremony,
    ) else {
        laravel::validation::invalid!(credential => "passkey");
    };

    let state = state.fresh()?;

    match SecondFactor::finish(&webauthn, &user, &answer, &state).await {
        Ok(due) => {
            // NOTE: ASVS 5.0 7.2.4: a new session token once the second factor is in.
            session.regenerate()?;
            SignedIn::start(&session, user.vereniging_id);
            SignedIn::hardware_key_due(&session, due);

            Ok(Redirect::intended(home::show, ()))
        }
        Err(error) if error.status() == 422 => {
            // NOTE: ASVS 5.0 16.3.1: a failed second factor is logged, with ids only.
            tracing::info!(request = %request_id, user = i64::from(user.id), "a second factor was refused");
            inertia.flash("secondFactor", "refused");

            Ok(redirect!(show))
        }
        Err(error) => Err(error),
    }
}
