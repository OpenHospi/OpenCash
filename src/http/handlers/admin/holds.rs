// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The hold the stichting's bestuur records while an order to preserve a vereniging's data runs.

use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::http::handlers::admin::verenigingen;
use crate::models::{Admin, AdminAction, AdminAuditRecord, AdminVereniging};

// NOTE: docs/ARCHITECTURE.md 4.11 and 4.14: the deletion that runs by itself, the retention
// schedule, deletes nothing while a preservation order runs. Only the bestuur decides; the admin
// audit log holds the decision and no detail of the order, which may be secret (Sv 126bb lid 5).
async fn decide(session: &Session, vereniging: &AdminVereniging, action: AdminAction) -> laravel::Result<()> {
    let admin = Admin::of(session)?;
    laravel::abort_if(!admin.role.decides(), 403)?;
    AdminAuditRecord::record(&admin, action, Some(vereniging.id))
        .await
        .map(drop)
}

/// Records that an order to preserve the vereniging's data runs.
pub async fn store(session: Session, vereniging: AdminVereniging, inertia: Inertia) -> laravel::Result<Redirect> {
    if !vereniging.held {
        decide(&session, &vereniging, AdminAction::HoldStarted).await?;
        inertia.flash("changed", true);
    }

    Ok(redirect!(verenigingen::show, vereniging.id))
}

/// Records that the order to preserve the vereniging's data ended.
pub async fn destroy(session: Session, vereniging: AdminVereniging, inertia: Inertia) -> laravel::Result<Redirect> {
    if vereniging.held {
        decide(&session, &vereniging, AdminAction::HoldLifted).await?;
        inertia.flash("changed", true);
    }

    Ok(redirect!(verenigingen::show, vereniging.id))
}
