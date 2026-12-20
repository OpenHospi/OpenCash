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

    // A page whose address carries `?lang=` would choose that language again, so it comes back
    // without it.
    Ok(
        match session
            .previous_url()
            .as_deref()
            .and_then(|url| url.split_once("?lang="))
        {
            Some((page, _)) => Redirect::to(page),
            None => Redirect::back(),
        },
    )
}
