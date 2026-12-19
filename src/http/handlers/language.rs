// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use crate::models::{Locale, User};
use laravel::auth::Auth;
use laravel::prelude::*;

// NOTE: laravel-rust 0.4 validation.md, "Custom messages and labels": each message
// is a key of the frontend's `validation` messages, translated in the user's language.
#[laravel::input]
#[validate(anyone)]
pub struct UpdateLanguage {
    #[validate(required.message("language"), invalid = "language")]
    locale: Locale,
}

/// Stores the chosen language in the session, and on a signed-in user for the e-mail the user
/// gets, and returns to the page.
pub async fn update(
    auth: Auth<User>,
    session: Session,
    Valid(input): Valid<UpdateLanguage>,
) -> laravel::Result<Redirect> {
    session.put("locale", input.locale);
    if let Some(user) = auth.user().await? {
        user.choose_language(input.locale).await?;
    }

    Ok(Redirect::back())
}
