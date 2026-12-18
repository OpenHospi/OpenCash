// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Koppelingen: the vereniging's Congressus API key (docs/ARCHITECTURE.md 4.4)
//! and Mollie account (5.1).

use laravel::auth::{Authenticated, Authorizable};
use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use serde_json::json;

use crate::config::mollie::Mollie;
use crate::http::handlers::home;
use crate::models::{CongressusInvoice, CongressusKey, IntegrationPolicy, MollieConnection, RolePolicy, User};

/// Shows whether Mollie is connected, to which organisation and since when.
pub async fn index(Authenticated(user): Authenticated<User>, config: Section<Mollie>) -> laravel::Result<Page> {
    user.authorize(RolePolicy::view, ()).await?;
    let congressus = match CongressusKey::of(user.vereniging_id).await? {
        Some(key) => Some(json!({
            "savedAt": key.saved_at,
            "syncOutcome": key.sync_outcome,
            "syncedAt": key.synced_at,
            "syncAttemptedAt": key.sync_attempted_at,
            "refused": key.refused,
            "invoices": CongressusInvoice::query()
                .filter(CongressusInvoice::vereniging_id.eq(user.vereniging_id))
                .count()
                .await?,
        })),
        None => None,
    };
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
            congressus,
            mollie,
            mollieAvailable => config.app().is_some(),
            canEdit => user.can(IntegrationPolicy::connect, ()).await?,
        },
    ))
}
