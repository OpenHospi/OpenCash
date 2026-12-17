// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use serde_json::{Value, json};

use crate::models::{Concept, LedgerPolicy, RoleKind, RolePolicy, User, Vereniging};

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
    let mut items = vec![json!({ "href": "/home", "page": "overzicht" })];
    if user.can(LedgerPolicy::view, ()).await? {
        let mut boekingen = json!({ "href": "/boekingen", "page": "boekingen" });
        // Concepten are the own drafts of whoever books.
        if user.can(LedgerPolicy::book, ()).await? {
            let count = Concept::count_of(user).await?;
            boekingen["children"] = json!([{ "href": "/boekingen/concepten", "page": "concepten", "count": count }]);
        }
        items.push(boekingen);
        items.push(json!({ "page": "rapporten", "children": [
            { "href": "/rapporten/grootboek", "page": "grootboek" },
            { "href": "/rapporten/saldibalans", "page": "saldibalans" },
            { "href": "/rapporten/staat-van-baten-en-lasten", "page": "resultaat" },
            { "href": "/rapporten/kostenplaatsen", "page": "kostenplaatsRapport" },
        ] }));
    }
    let mut navigation = vec![json!({ "items": items })];
    let settings = if user.can(RolePolicy::view, ()).await? {
        Some("/settings/users")
    } else if user.can(LedgerPolicy::view, ()).await? {
        Some("/settings/kostenplaatsen")
    } else {
        None
    };
    if let Some(href) = settings {
        navigation.push(json!({ "end": true, "items": [{ "href": href, "page": "instellingen" }] }));
    }
    let read_only = match user.role().await?.map(|role| role.kind) {
        Some(RoleKind::Kascommissie) => Some("kascommissie"),
        Some(RoleKind::AspirantPenningmeester) => Some("aspirant"),
        _ => None,
    };

    Ok(json!({
        "vereniging": vereniging.name,
        "user": { "name": person.name, "email": person.email },
        "account": "/account/passkeys",
        "banner": null,
        "readOnly": read_only,
        "navigation": navigation,
    }))
}
