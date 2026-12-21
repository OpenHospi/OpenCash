// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authenticated;
use laravel::container::Inject;
use laravel::http::RequestId;
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};
use webauthn_rs::prelude::{PasskeyAuthentication, PublicKeyCredential, Webauthn};

use crate::http::handlers::account_passkeys::{refusal, refused};
use crate::http::handlers::issuer_sign_in;
use crate::http::handlers::passkey_sign_in::answer;
use crate::http::middleware::SignedIn;
use crate::models::CHALLENGE_LIFETIME;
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
    confirmation: Option<PublicKeyCredential>,
}

/// Ends every other session of the user after a fresh sign-in, with a passkey or, for a user
/// without one, at the vereniging's issuer, and keeps this one signed in under a new session id.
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
    if Passkey::of(&user).await?.is_empty() {
        if !issuer_sign_in::reauthenticated(&session, user.id, issuer_sign_in::FRESH) {
            tracing::info!(
                user = %user.id,
                vereniging = %user.vereniging_id,
                request = %request_id,
                "ending the other sessions without a fresh issuer sign-in was refused"
            );
            invalid!(credential => "issuerAgain");
        }
    } else {
        let ceremony = session
            .pull::<Ceremony>(CEREMONY)
            .filter(|ceremony| laravel::now().timestamp().duration_since(ceremony.issued) < CHALLENGE_LIFETIME);
        let confirmation = answer::<Ending>(&request).and_then(|body| body.confirmation);
        let (Some(confirmation), Some(ceremony)) = (confirmation, ceremony) else {
            return refused(&user, &request_id);
        };
        if let Err(error) = Passkey::confirm(&webauthn, &user, &confirmation, &ceremony.confirm).await {
            return refusal(error, &user, &request_id);
        }
    }
    User::end_sessions(&user, user.id).await?;
    session.regenerate()?;
    SignedIn::start(&session, user.vereniging_id);
    inertia.flash("endedOthers", true);

    Ok(Redirect::back())
}
