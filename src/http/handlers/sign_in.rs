// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::auth::Auth;
use laravel::inertia::{self, Inertia, Page};
use laravel::prelude::*;

use crate::http::handlers::passkey_sign_in;
use crate::models::User;

/// Shows the sign-in page, which asks for the e-mail address only.
#[laravel::auth::page(login)]
pub async fn show() -> Page {
    inertia::render("Auth/SignIn", ())
}

#[laravel::input]
#[validate(anyone)]
pub struct SignIn {
    #[transform(lowercase)]
    #[validate(required.message("email"), email.message("email"), max_length(254).message("email"))]
    email: String,
}

/// Takes the e-mail address and goes on to the passkey prompt.
// NOTE: ASVS 5.0 6.3.8: the address is never looked up, so every address gets the same answer in
// the same time. Routing a verified domain to its vereniging's OIDC issuer is #45.
pub async fn store(Valid(_): Valid<SignIn>) -> Redirect {
    redirect!(passkey_sign_in::show)
}

/// Signs the user out and ends the session on the server.
pub async fn destroy(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia.clear_history();

    Ok(redirect!(show))
}
