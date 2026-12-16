// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};

use crate::http::handlers::shell;
use crate::models::User;

/// Shows the home page of the signed-in user, in the frame of the app.
#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let shell = shell::of(&user).await?;

    Ok(inertia::render("Home", props! { shell }))
}
