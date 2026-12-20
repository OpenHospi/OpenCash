// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A new e-mail address for the user's own account, which a link to that address confirms.

use laravel::auth::Authenticated;
use laravel::container::Inject;
use laravel::http::RequestId;
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::time::{SignedDuration, Timestamp};
use laravel::validation::{Validate, invalid};
use serde::{Deserialize, Serialize};
use webauthn_rs::prelude::{PasskeyAuthentication, PublicKeyCredential, Webauthn};

use crate::http::handlers::account_passkeys::{CHALLENGE_LIFETIME, refusal, refused};
use crate::http::handlers::passkey_sign_in::answer;
use crate::http::handlers::{issuer_sign_in, profiles};
use crate::models::{Passkey, ProfileError, User};

const CEREMONY: &str = "email_change";

/// The session key that sends the issuer's re-authentication back to Profiel.
pub(crate) const ASKED: &str = "email_change_reauthentication";

// NOTE: OIDC Core 1.0 section 3.1.2.1 (`max_age`) and the decision on #902: the issuer's sign-in
// counts for 5 minutes after its `auth_time`, as for a handover.
pub(crate) const FRESH: SignedDuration = SignedDuration::from_mins(5);

/// The challenge of the fresh passkey sign-in a new address asks.
#[derive(Serialize, Deserialize)]
pub(crate) struct Ceremony {
    confirm: PasskeyAuthentication,
    issued: Timestamp,
}

impl Ceremony {
    /// Keeps the challenge Profiel shows.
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

/// The new address, with the answer to Profiel's sign-in challenge for a user with a passkey, as
/// `PublicKeyCredential.toJSON()` gives it.
#[derive(Deserialize)]
struct Body {
    email: Option<String>,
    confirmation: Option<PublicKeyCredential>,
}

/// The new address, checked as an input.
#[laravel::input]
#[validate(authenticated)]
pub struct NewEmail {
    #[validate(required.message("email"), email.message("email"), max_length(254).message("email"))]
    email: String,
}

/// Keeps the new address in the body and sends the link that confirms it, after a fresh sign-in:
/// a passkey in `confirmation`, or at the vereniging's issuer for a user without a passkey.
// NOTE: ASVS 5.0 7.5.1: a change of the e-mail address, which account recovery uses, asks a full
// re-authentication first; decision on #1091 (owner, 2026-12-20): the address counts after its link.
pub async fn store(
    webauthn: Inject<Webauthn>,
    Authenticated(mut user): Authenticated<User>,
    session: Session,
    inertia: Inertia,
    request_id: RequestId,
    request: Request,
) -> laravel::Result<Redirect> {
    if user.synced().await? {
        return Err(ProfileError::Synced.into());
    }
    let body = answer::<Body>(&request);
    let input = NewEmail {
        email: body
            .as_ref()
            .and_then(|body| body.email.as_deref())
            .map(|email| email.trim().to_owned())
            .unwrap_or_default(),
    };
    input.validate().await?;
    if input.email.eq_ignore_ascii_case(&user.person().await?.email) {
        invalid!(email => "emailUnchanged");
    }
    if Passkey::of(&user).await?.is_empty() {
        if !issuer_sign_in::reauthenticated(&session, user.id, FRESH) {
            tracing::info!(
                user = %user.id,
                vereniging = %user.vereniging_id,
                request = %request_id,
                "an e-mail change without a fresh issuer sign-in was refused"
            );
            invalid!(credential => "issuerAgain");
        }
    } else {
        let ceremony = session
            .pull::<Ceremony>(CEREMONY)
            .filter(|ceremony| laravel::now().timestamp().duration_since(ceremony.issued) < CHALLENGE_LIFETIME);
        let (Some(confirmation), Some(ceremony)) = (body.and_then(|body| body.confirmation), ceremony) else {
            return refused(&user, &request_id);
        };
        if let Err(error) = Passkey::confirm(&webauthn, &user, &confirmation, &ceremony.confirm).await {
            return refusal(error, &user, &request_id);
        }
    }
    session.regenerate()?;
    user.ask_email_change(&input.email).await?;
    inertia.flash("emailAsked", true);

    Ok(redirect!(profiles::index))
}
