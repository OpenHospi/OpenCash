// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;

use crate::http::middleware::SignedIn;
use crate::models::{AuditAction, AuditRecord, User};

/// Ends every other session of the user and keeps this one signed in, under a new session id.
// NOTE: ASVS 5.0 7.4.3: after a change to an authentication factor the user may end the other
// sessions; `scope_to_vereniging` refuses a session signed in before this moment.
pub async fn destroy(Authenticated(mut user): Authenticated<User>, session: Session) -> laravel::Result<Redirect> {
    update!(user {
        sessions_ended_at: laravel::now().timestamp()
    })
    .await?;
    AuditRecord::write(Some(user.id), AuditAction::SessionsEnded, user.id.into(), None).await?;
    session.regenerate()?;
    SignedIn::start(&session, user.vereniging_id);

    Ok(Redirect::back())
}
