// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::prelude::*;
use serde::{Deserialize, Serialize};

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
}

// NOTE: laravel-rust 0.3 validation.md, "Custom messages and labels": each message
// is a key of the frontend's `validation` messages, translated in the user's language.
#[laravel::input]
#[validate(anyone)]
pub struct UpdateLanguage {
    #[validate(required.message("language"), invalid = "language")]
    locale: Locale,
}

/// Stores the chosen language in the session and returns to the page.
pub async fn update(session: Session, Valid(input): Valid<UpdateLanguage>) -> Redirect {
    session.put("locale", input.locale);
    Redirect::back()
}
