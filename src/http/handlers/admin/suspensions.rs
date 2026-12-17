// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::http::handlers::admin::verenigingen;
use crate::models::{Admin, AdminAction, AdminAuditRecord, AdminVereniging, VerenigingStatus};

/// Suspends a vereniging, a decision of the stichting's bestuur. The database sets the status in
/// the same transaction as the audit record.
pub async fn store(session: Session, vereniging: AdminVereniging, inertia: Inertia) -> laravel::Result<Redirect> {
    let admin = Admin::of(&session)?;
    laravel::abort_if(!admin.role.decides(), 403)?;
    if vereniging.status != VerenigingStatus::Suspended {
        AdminAuditRecord::record(&admin, AdminAction::VerenigingSuspended, Some(vereniging.id)).await?;
        inertia.flash("changed", true);
    }

    Ok(redirect!(verenigingen::show, vereniging.id))
}
