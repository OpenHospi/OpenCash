// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::http::handlers::admin::verenigingen;
use crate::models::{Admin, AdminAction, AdminAuditRecord, AdminVereniging, VerenigingStatus};

/// Approves a pending vereniging. The database makes it active in the same transaction as the audit
/// record, and the app mails the bestuur within a minute.
// NOTE: docs/ARCHITECTURE.md 4.3: a person of the team decides; support and the bestuur both may.
pub async fn store(session: Session, vereniging: AdminVereniging, inertia: Inertia) -> laravel::Result<Redirect> {
    let admin = Admin::of(&session)?;
    laravel::abort_if(vereniging.status != VerenigingStatus::Pending, 409)?;
    AdminAuditRecord::record(&admin, AdminAction::VerenigingApproved, Some(vereniging.id)).await?;
    inertia.flash("changed", true);

    Ok(redirect!(verenigingen::show, vereniging.id))
}
