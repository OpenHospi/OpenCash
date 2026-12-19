// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The handover of the user's own account to a new person, after a fresh sign-in.

use laravel::auth::{Auth, Authenticated};
use laravel::container::Inject;
use laravel::http::RequestId;
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::validation::Validate;
use webauthn_rs::prelude::Webauthn;

use crate::http::handlers::passkey_sign_in::answer;
use crate::http::handlers::{account_passkeys, sign_in};
use crate::models::{PasskeyReset, User};

/// The new person's name.
#[laravel::input]
#[validate(authenticated)]
pub struct Handover {
    #[validate(required.message("required"), max_length(200).message("name"))]
    name: String,
}

/// Gives the user's own account to the new person named in the body, after a fresh sign-in with a
/// passkey in its `confirmation`; the sessions end, so the user signs in no more.
// NOTE: ASVS 5.0 7.5.1: a change to the account's credentials asks a full re-authentication first;
// owner decision on #853 (2026-12-19): the holder hands over in one step.
pub async fn store(
    webauthn: Inject<Webauthn>,
    Authenticated(user): Authenticated<User>,
    auth: Auth<User>,
    inertia: Inertia,
    session: Session,
    request_id: RequestId,
    request: Request,
) -> laravel::Result<Redirect> {
    let handover = Handover {
        name: answer::<Handover>(&request)
            .map(|body| body.name.trim().to_owned())
            .unwrap_or_default(),
    };
    handover.validate().await?;
    account_passkeys::confirmed(&webauthn, &user, &session, &request_id, &request).await?;
    PasskeyReset::hand_over_own(&user, &handover.name).await?;
    auth.logout().await?;
    inertia.clear_history();

    Ok(redirect!(sign_in::show))
}
