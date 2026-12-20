// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authenticated;
use laravel::container::Inject;
use laravel::http::RequestId;
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use webauthn_rs::prelude::{PasskeyAuthentication, PublicKeyCredential, Webauthn};

use crate::http::handlers::account_passkeys::{CHALLENGE_LIFETIME, refusal, refused};
use crate::http::handlers::passkey_sign_in::answer;
use crate::http::middleware::SignedIn;
use crate::models::{Passkey, User};

const CEREMONY: &str = "other_sessions";

/// The challenge of the fresh sign-in that ending the other sessions asks.
#[derive(Serialize, Deserialize)]
pub(crate) struct Ceremony {
    confirm: PasskeyAuthentication,
    issued: Timestamp,
}

impl Ceremony {
    /// Keeps the challenge Sessies shows.
    pub(crate) fn put(session: &Session, confirm: PasskeyAuthentication) {
        session.put(
            CEREMONY,
            Self {
                confirm,
                issued: laravel::now().timestamp(),
            },
        );
    }
}

/// The answer to the page's sign-in challenge, as `PublicKeyCredential.toJSON()` gives it.
#[derive(Deserialize)]
struct Ending {
    confirmation: PublicKeyCredential,
}

/// Ends every other session of the user after a fresh passkey sign-in, and keeps this one signed
/// in under a new session id.
// NOTE: ASVS 5.0 7.5.2: the user terminates the other sessions having authenticated again; 7.4.3:
// `scope_to_vereniging` refuses a session signed in before this moment.
pub async fn destroy(
    webauthn: Inject<Webauthn>,
    Authenticated(user): Authenticated<User>,
    session: Session,
    inertia: Inertia,
    request_id: RequestId,
    request: Request,
) -> laravel::Result<Redirect> {
    let ceremony = session
        .pull::<Ceremony>(CEREMONY)
        .filter(|ceremony| laravel::now().timestamp().duration_since(ceremony.issued) < CHALLENGE_LIFETIME);
    let (Some(body), Some(ceremony)) = (answer::<Ending>(&request), ceremony) else {
        return refused(&user, &request_id);
    };
    if let Err(error) = Passkey::confirm(&webauthn, &user, &body.confirmation, &ceremony.confirm).await {
        return refusal(error, &user, &request_id);
    }
    User::end_sessions(&user, user.id).await?;
    session.regenerate()?;
    SignedIn::start(&session, user.vereniging_id);
    inertia.flash("endedOthers", true);

    Ok(Redirect::back())
}
