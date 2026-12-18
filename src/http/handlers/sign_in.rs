// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Auth;
use laravel::container::Inject;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use webauthn_rs::prelude::Webauthn;

use crate::http::handlers::{issuer_sign_in, passkey_sign_in};
use crate::models::{SignInDomain, User};

/// Shows the sign-in page, which asks for the e-mail address and offers the browser's passkeys in
/// its autofill (WebAuthn Level 3, 5.1.4.1, conditional mediation).
#[laravel::auth::page(login)]
pub async fn show(webauthn: Inject<Webauthn>, session: Session) -> laravel::Result<Page> {
    let options = passkey_sign_in::challenge(&webauthn, &session, None)?;

    // NOTE: ASVS 5.0 14.3.1: every session that ends lands here, by a sign-out, a timeout or a role
    // change, so the back button can no longer decrypt a page of it.
    Ok(inertia::render("Auth/SignIn", props! { options => options }).clear_history())
}

#[laravel::input]
#[validate(anyone)]
pub struct SignIn {
    #[transform(lowercase)]
    #[validate(required.message("email"), email.message("email"), max_length(254).message("email"))]
    email: String,
}

/// Takes the e-mail address and sends it to the issuer of the vereniging that verified its domain,
/// or else on to the passkey prompt.
// NOTE: ASVS 5.0 6.3.8: only the domain is looked up, never the address, so every address of a domain
// gets the same answer; ASVS 5.0 6.8.1: only a domain its vereniging proved routes (ARCHITECTURE 4.4).
pub async fn store(session: Session, inertia: Inertia, Valid(form): Valid<SignIn>) -> laravel::Result<Response> {
    if let Some(vereniging) = SignInDomain::route(&form.email).await?
        && let Some(leave) = issuer_sign_in::leave(vereniging, &session, &inertia).await?
    {
        return Ok(leave.into_response());
    }

    Ok(redirect!(passkey_sign_in::show).into_response())
}

/// Signs the user out and ends the session on the server.
pub async fn destroy(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia.clear_history();

    Ok(redirect!(show))
}
