// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};

use crate::models::User;

/// Shows the user's language and theme; the language comes with every page and the theme stays in
/// the browser.
pub async fn index(Authenticated(_): Authenticated<User>) -> Page {
    inertia::render("Account/Weergave", props! {})
}
