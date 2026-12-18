// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Auth;
use laravel::container::Inject;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use webauthn_rs::prelude::Webauthn;

use crate::http::handlers::{issuer_sign_in, passkey_sign_in, sign_in_choices};
use crate::models::{SignInDomain, User, UserId, VerenigingId};

/// Shows the sign-in page, which asks for the e-mail address and offers the browser's passkeys in
/// its autofill (WebAuthn Level 3, 5.1.4.1, conditional mediation) and behind a button.
#[laravel::auth::page(login)]
pub async fn show(webauthn: Inject<Webauthn>, session: Session) -> laravel::Result<Page> {
    session.forget(passkey_sign_in::VERENIGING);
    session.forget(ACCOUNTS);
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

/// The accounts of the address the sign-in screen took, while their user picks a vereniging.
pub(crate) const ACCOUNTS: &str = "sign_in_accounts";

/// Takes the e-mail address and looks it up: an account that signs in through its vereniging's
/// issuer goes there, any other to the passkey prompt of its vereniging, and accounts at two
/// verenigingen to the choice between them. An address OpenCash does not know is refused.
// NOTE: owner, 2026-12-18 (#707): the address is looked up, a recorded deviation from ASVS 5.0 6.3.8
// at level 3 whose mitigation is the rate limit of 6.3.1 (ARCHITECTURE 4.4).
pub async fn store(session: Session, inertia: Inertia, Valid(form): Valid<SignIn>) -> laravel::Result<Response> {
    let accounts = User::signing_in(&form.email).await?;
    match accounts.as_slice() {
        [] => {
            if let Some(vereniging) = SignInDomain::route(&form.email).await?
                && let Some(leave) = issuer_sign_in::leave(vereniging, &session, &inertia).await?
            {
                return Ok(leave.into_response());
            }
            invalid!(email => "noAccount");
        }
        [user] => route(user, &session, &inertia).await,
        _ => {
            let accounts: Vec<(VerenigingId, UserId)> =
                accounts.iter().map(|user| (user.vereniging_id, user.id)).collect();
            session.put(ACCOUNTS, accounts);
            Ok(redirect!(sign_in_choices::show).into_response())
        }
    }
}

/// Sends an account to its issuer when it signs in through one, or else to the passkey prompt of its
/// vereniging.
pub(crate) async fn route(user: &User, session: &Session, inertia: &Inertia) -> laravel::Result<Response> {
    if user.issuer_subject_index.is_some()
        && let Some(leave) = issuer_sign_in::leave(user.vereniging_id, session, inertia).await?
    {
        return Ok(leave.into_response());
    }
    session.put(passkey_sign_in::VERENIGING, user.vereniging_id);

    Ok(redirect!(passkey_sign_in::show).into_response())
}

/// Signs the user out and ends the session on the server.
pub async fn destroy(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia.clear_history();

    Ok(redirect!(show))
}
