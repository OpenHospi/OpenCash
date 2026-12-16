// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::auth::Auth;
use laravel::container::Inject;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use webauthn_rs::prelude::{DiscoverableAuthentication, PublicKeyCredential, RequestChallengeResponse, Webauthn};

use crate::http::handlers::home;
use crate::http::middleware::SignedIn;
use crate::models::{Passkey, PasskeyError, User, Vereniging, VerenigingId};

const CEREMONY: &str = "passkey_sign_in";

/// A sign-in that waits for the authenticator: the challenge, and the vereniging of the link.
#[derive(Serialize, Deserialize)]
struct Ceremony {
    vereniging: Option<VerenigingId>,
    state: DiscoverableAuthentication,
}

/// Shows the passkey prompt with a new challenge, for any vereniging.
pub async fn show(webauthn: Inject<Webauthn>, session: Session) -> laravel::Result<Page> {
    prompt(&webauthn, &session, None)
}

/// Shows the passkey prompt with a new challenge, for the vereniging of a sign-in link or for any.
pub(crate) fn prompt(webauthn: &Webauthn, session: &Session, vereniging: Option<&Vereniging>) -> laravel::Result<Page> {
    let options = challenge(webauthn, session, vereniging.map(|vereniging| vereniging.id))?;

    Ok(inertia::render(
        "Auth/Passkey",
        props! {
            vereniging => vereniging.map(|vereniging| &vereniging.name),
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
    session.put(CEREMONY, Ceremony { vereniging, state });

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
    request: Request,
) -> laravel::Result<Redirect> {
    let answer: PublicKeyCredential =
        serde_json::from_value(request.json::<serde_json::Value>()?).map_err(|_| PasskeyError::Refused)?;
    let Some(ceremony) = session.pull::<Ceremony>(CEREMONY) else {
        laravel::validation::invalid!(credential => "passkey");
    };

    match Passkey::sign_in(&webauthn, &answer, ceremony.state, ceremony.vereniging).await {
        Ok(user) => {
            auth.login(&user).await?;
            SignedIn::start(&session, user.vereniging_id);

            Ok(Redirect::intended(home::show, ()))
        }
        Err(error) if error.status() == 422 => {
            tracing::info!("a passkey sign-in was refused");
            laravel::validation::invalid!(credential => "passkey");
        }
        Err(error) => Err(error),
    }
}
