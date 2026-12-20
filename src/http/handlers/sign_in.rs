// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Auth;
use laravel::container::Inject;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use webauthn_rs::prelude::Webauthn;

use crate::http::handlers::{issuer_sign_in, passkey_sign_in, sign_in_methods, sign_in_verenigingen};
use crate::models::{SignInDomain, User};

/// Shows the sign-in page, which asks for the e-mail address, offers the browser's passkeys in its
/// autofill (WebAuthn Level 3, 5.1.4.1, conditional mediation) and behind a button, and the
/// vereniging this browser last signed in to.
#[laravel::auth::page(login)]
pub async fn show(webauthn: Inject<Webauthn>, session: Session, request: Request) -> laravel::Result<Page> {
    session.forget(passkey_sign_in::VERENIGING);
    let options = passkey_sign_in::challenge(&webauthn, &session, None)?;
    let last = sign_in_verenigingen::remembered(&request).await?;

    // NOTE: ASVS 5.0 14.3.1: every session that ends lands here, by a sign-out, a timeout or a role
    // change, so the back button can no longer decrypt a page of it.
    Ok(inertia::render("Auth/SignIn", props! { options => options, last => last }).clear_history())
}

#[laravel::input]
#[validate(anyone)]
pub struct SignIn {
    #[transform(lowercase)]
    #[validate(required.message("email"), email.message("email"), max_length(254).message("email"))]
    email: String,
}

/// Takes the e-mail address: one at a domain a vereniging verified goes to that vereniging's
/// issuer, and every other address to the same choice between a passkey and the vereniging's own
/// sign-in.
// NOTE: ASVS 5.0 6.3.8 (owner, 2026-12-19; #812): only the domain is looked up, never the address,
// so the answer is the same for an unknown address and for one with accounts.
pub async fn store(session: Session, inertia: Inertia, Valid(form): Valid<SignIn>) -> laravel::Result<Response> {
    if let Some(vereniging) = SignInDomain::route(&form.email).await?
        && let Some(leave) = issuer_sign_in::leave(vereniging, true, &session, &inertia).await?
    {
        return Ok(leave.into_response());
    }

    Ok(redirect!(sign_in_methods::show).into_response())
}

/// Signs the user out and ends the session on the server.
pub async fn destroy(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia.clear_history();

    Ok(redirect!(show))
}
