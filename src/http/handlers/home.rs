// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use serde_json::{Value, json};

use crate::models::{RolePolicy, User, Vereniging};

/// Shows the home page of the signed-in user, in the frame of the app.
#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render("Home", props! { shell => shell(&user).await? }))
}

/// Describes the frame of the app for `user`: the vereniging, the user and the pages they may open.
///
/// # Errors
///
/// Returns the database's error, or a key error when the person fields do not decrypt.
pub async fn shell(user: &User) -> laravel::Result<Value> {
    let vereniging = Vereniging::find_or_fail(user.vereniging_id).await?;
    let person = user.person().await?;
    let mut navigation = vec![json!({ "items": [{ "href": "/home", "page": "overzicht" }] })];
    if user.can(RolePolicy::view, ()).await? {
        navigation.push(json!({ "end": true, "items": [{ "href": "/settings/users", "page": "instellingen" }] }));
    }

    Ok(json!({
        "vereniging": vereniging.name,
        "user": { "name": person.name, "email": person.email },
        "account": "/account/passkeys",
        "banner": null,
        "readOnly": null,
        "navigation": navigation,
    }))
}
