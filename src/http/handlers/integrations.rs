// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Koppelingen: the vereniging's Mollie account (docs/ARCHITECTURE.md 5.1).

use laravel::auth::{Authenticated, Authorizable};
use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use serde_json::json;

use crate::config::mollie::Mollie;
use crate::http::handlers::home;
use crate::models::{IntegrationPolicy, MollieConnection, RolePolicy, User};

/// Shows whether Mollie is connected, to which organisation and since when.
pub async fn index(Authenticated(user): Authenticated<User>, config: Section<Mollie>) -> laravel::Result<Page> {
    user.authorize(RolePolicy::view, ()).await?;
    let mollie = match MollieConnection::of(user.vereniging_id).await? {
        Some(connection) => Some(json!({
            "organization": connection.organization_name().await?,
            "connectedAt": connection.connected_at,
        })),
        None => None,
    };

    Ok(inertia::render(
        "Settings/Koppelingen",
        props! {
            shell => home::shell(&user).await?,
            mollie,
            mollieAvailable => config.app().is_some(),
            canEdit => user.can(IntegrationPolicy::connect, ()).await?,
        },
    ))
}
