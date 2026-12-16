// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use serde_json::json;

use crate::models::{User, Vereniging};

/// Shows the home page of the signed-in user, in the frame of the app.
#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let vereniging = Vereniging::find_or_fail(user.vereniging_id).await?;
    let person = user.person().await?;

    Ok(inertia::render(
        "Home",
        props! {
            shell => json!({
                "vereniging": vereniging.name,
                "user": { "name": person.name, "email": person.email },
                "account": null,
            "banner": null,
                "navigation": [{ "items": [{ "href": "/home", "page": "overzicht" }] }],
            }),
        },
    ))
}
