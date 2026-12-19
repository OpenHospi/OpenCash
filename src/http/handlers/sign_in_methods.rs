// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The choice between a passkey and the vereniging's own sign-in, the same for every address.

use laravel::container::Inject;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use webauthn_rs::prelude::Webauthn;

use crate::http::handlers::{passkey_sign_in, sign_in_verenigingen};

/// Shows "Inloggen met passkey" and "Inloggen via je vereniging", with the vereniging this browser
/// last signed in to first.
pub async fn show(webauthn: Inject<Webauthn>, session: Session, request: Request) -> laravel::Result<Page> {
    session.forget(passkey_sign_in::VERENIGING);
    let options = passkey_sign_in::challenge(&webauthn, &session, None)?;
    let last = sign_in_verenigingen::remembered(&request).await?;

    Ok(inertia::render(
        "Auth/SignInMethods",
        props! { options => options, last => last },
    ))
}
