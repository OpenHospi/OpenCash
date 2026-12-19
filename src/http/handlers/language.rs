// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Auth;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::models::User;

/// Lists the languages of the interface; Dutch is the default.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    #[default]
    Nl,
    En,
}

impl Locale {
    /// Returns the language the session holds, or Dutch.
    pub fn of(request: &Request) -> Self {
        request
            .session()
            .ok()
            .and_then(|session| session.get("locale"))
            .unwrap_or_default()
    }

    /// Writes cents as money in the language: "€ 1.234,05" or "€1,234.05".
    pub fn money(self, cents: i64) -> String {
        let (thousands, point, space) = match self {
            Self::Nl => ('.', ',', " "),
            Self::En => (',', '.', ""),
        };
        let amount = opencash_money::grouped(cents, Some(thousands), point);
        match amount.strip_prefix('-') {
            Some(magnitude) => format!("-€{space}{magnitude}"),
            None => format!("€{space}{amount}"),
        }
    }
}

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
