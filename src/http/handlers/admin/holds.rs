// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The hold the stichting's bestuur records while an order to preserve a vereniging's data runs.

use laravel::db::DatabaseError;
use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::http::handlers::admin::verenigingen;
use crate::models::{Admin, AdminAction, AdminAuditRecord, AdminVereniging};

// NOTE: docs/ARCHITECTURE.md 4.11 and 4.14: the deletion that runs by itself, the retention
// schedule, deletes nothing while a preservation order runs. Only the bestuur decides; the admin
// audit log holds the decision and no detail of the order, which may be secret (Sv 126bb lid 5).
// The database refuses a start where a hold runs and a lift where none does, also for two
// decisions at once, so a repeated click changes nothing.
async fn decide(
    session: &Session,
    vereniging: &AdminVereniging,
    action: AdminAction,
    inertia: &Inertia,
) -> laravel::Result<Redirect> {
    let admin = Admin::of(session)?;
    laravel::abort_if(!admin.role.decides(), 403)?;
    match AdminAuditRecord::record(&admin, action, Some(vereniging.id)).await {
        Ok(_) => {
            inertia.flash("changed", true);
        }
        Err(error) if unchanged(&error) => {}
        Err(error) => return Err(error),
    }

    Ok(redirect!(verenigingen::show, vereniging.id))
}

/// Tells whether `error` is the database refusing a hold that is already as asked.
fn unchanged(error: &laravel::Error) -> bool {
    error
        .downcast_ref::<DatabaseError>()
        .and_then(DatabaseError::as_server_error)
        .and_then(|server| server.constraint.as_deref())
        == Some("hold_changes")
}

/// Records that an order to preserve the vereniging's data runs.
pub async fn store(session: Session, vereniging: AdminVereniging, inertia: Inertia) -> laravel::Result<Redirect> {
    decide(&session, &vereniging, AdminAction::HoldStarted, &inertia).await
}

/// Records that the order to preserve the vereniging's data ended.
pub async fn destroy(session: Session, vereniging: AdminVereniging, inertia: Inertia) -> laravel::Result<Redirect> {
    decide(&session, &vereniging, AdminAction::HoldLifted, &inertia).await
}
