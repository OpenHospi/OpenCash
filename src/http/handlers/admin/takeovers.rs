// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The decision of the stichting's bestuur on a takeover request (#557): approval sends the
//! applicant the normal invitation as penningmeester, through the app; refusal ends the request.

use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::http::handlers::admin::verenigingen;
use crate::models::{Admin, AdminAction, AdminAuditRecord, AdminTakeoverRequest, AdminVereniging, OBJECTION_DAYS};

// NOTE: decision on #557 (owner, 2026-12-18): the team checks the extract within the 14 days and
// invites only after them, without an objection; the database refuses an approval before then.
async fn decide(session: &Session, vereniging: &AdminVereniging, action: AdminAction) -> laravel::Result<()> {
    let admin = Admin::of(session)?;
    laravel::abort_if(!admin.role.decides(), 403)?;
    let now = laravel::now().timestamp();
    let mut decidable = false;
    if let Some(request) = AdminTakeoverRequest::last(vereniging.id).await?
        && request.objected_at.is_none()
        && request.refused_at.is_none()
        && request.approved_at.is_none()
    {
        decidable = action == AdminAction::TakeoverRefused
            || request.requested_at.checked_add((OBJECTION_DAYS * 24).hours())? <= now;
    }
    laravel::abort_if(!decidable, 409)?;
    AdminAuditRecord::record(&admin, action, Some(vereniging.id))
        .await
        .map(drop)
}

/// Approves the open takeover request after its 14 days to object.
pub async fn store(session: Session, vereniging: AdminVereniging, inertia: Inertia) -> laravel::Result<Redirect> {
    decide(&session, &vereniging, AdminAction::TakeoverApproved).await?;
    inertia.flash("changed", true);

    Ok(redirect!(verenigingen::show, vereniging.id))
}

/// Refuses the open takeover request.
pub async fn destroy(session: Session, vereniging: AdminVereniging, inertia: Inertia) -> laravel::Result<Redirect> {
    decide(&session, &vereniging, AdminAction::TakeoverRefused).await?;
    inertia.flash("changed", true);

    Ok(redirect!(verenigingen::show, vereniging.id))
}
