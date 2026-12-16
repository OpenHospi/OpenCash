// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The frame of every signed-in page: the vereniging, the user and the menu the role may open.

use serde_json::{Value, json};

use crate::models::{RoleKind, User, Vereniging};

/// Builds the frame the sidebar and the page header show for `user`.
///
/// # Errors
///
/// Returns a `404` when the user's vereniging is gone, a [`KeyError`](crate::encryption::KeyError)
/// when the person does not decrypt, and the database's error.
pub async fn of(user: &User) -> laravel::Result<Value> {
    let vereniging = Vereniging::find_or_fail(user.vereniging_id).await?;
    let person = user.person().await?;
    let role = user.role().await?.map(|role| role.kind);
    let mut navigation = vec![json!({ "items": [{ "href": "/home", "page": "overzicht" }] })];
    if role.is_some() {
        navigation.push(
            json!({ "end": true, "items": [{ "href": "/instellingen/kostenplaatsen", "page": "instellingen" }] }),
        );
    }
    let read_only = match role {
        Some(RoleKind::Kascommissie) => Some("kascommissie"),
        Some(RoleKind::AspirantPenningmeester) => Some("aspirant"),
        _ => None,
    };

    Ok(json!({
        "vereniging": vereniging.name,
        "user": { "name": person.name, "email": person.email },
        "account": null,
        "banner": null,
        "navigation": navigation,
        "readOnly": read_only,
    }))
}
