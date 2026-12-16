// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::auth::{Auth, Authenticated};
use laravel::inertia::Inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::http::handlers::sign_in;
use crate::models::{AuditAction, AuditRecord, User};

/// Ends every session of the user, this one too.
// NOTE: ASVS 5.0 7.4.1: `scope_to_vereniging` refuses any session signed in before this moment.
pub async fn destroy(
    Authenticated(mut user): Authenticated<User>,
    auth: Auth<User>,
    inertia: Inertia,
) -> laravel::Result<Redirect> {
    update!(user {
        sessions_ended_at: laravel::now().timestamp()
    })
    .await?;
    AuditRecord::write(Some(user.id), AuditAction::SessionsEnded, user.id.into(), None).await?;
    auth.logout().await?;
    inertia.clear_history();

    Ok(redirect!(sign_in::show))
}
