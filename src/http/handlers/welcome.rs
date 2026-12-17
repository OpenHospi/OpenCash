// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::head::{self, Head};
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use serde::Deserialize;

use crate::http::handlers::language::Locale;

/// The strings of `lang/<locale>/landing.json`, which search engines read before any script runs.
#[derive(Deserialize)]
struct Strings {
    title: String,
    description: String,
}

/// Shows the landing page to a guest; the route sends a signed-in user to the home page.
pub async fn show(request: Request) -> laravel::Result<Page> {
    let strings: Strings = serde_json::from_str(match Locale::of(&request) {
        Locale::Nl => include_str!("../../../lang/nl/landing.json"),
        Locale::En => include_str!("../../../lang/en/landing.json"),
    })?;
    head::merge(
        Head::new()
            .exact_title(strings.title)
            .description(strings.description)
            .canonical(),
    );

    Ok(inertia::render("Welcome", ()))
}
