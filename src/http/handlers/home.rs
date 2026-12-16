// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use serde_json::{Value, json};

use crate::models::{User, Vereniging};

/// Shows the home page of the signed-in user, in the frame of the app.
#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render("Home", props! { shell => shell(&user).await? }))
}

/// Returns the frame of the app for a signed-in user: the vereniging, the user and the pages.
pub(crate) async fn shell(user: &User) -> laravel::Result<Value> {
    let vereniging = Vereniging::find_or_fail(user.vereniging_id).await?;
    let person = user.person().await?;

    Ok(json!({
        "vereniging": vereniging.name,
        "user": { "name": person.name, "email": person.email },
        "account": "/account/passkeys",
        "banner": null,
        "navigation": [{ "items": [{ "href": "/home", "page": "overzicht" }] }],
    }))
}
