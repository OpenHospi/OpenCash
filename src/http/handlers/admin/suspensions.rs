// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::inertia::Inertia;
use laravel::model::create;
use laravel::prelude::*;

use crate::http::handlers::admin::verenigingen;
use crate::models::{Admin, AdminAction, AdminAuditRecord, AdminVereniging, VerenigingStatus};

#[laravel::input(fills = AdminAuditRecord)]
#[validate(anyone)]
pub struct LiftSuspension {
    #[validate(required.message("liftReason"), max_length(500).message("descriptionLength"))]
    reason: String,
}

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

/// Lifts a suspension, a decision of the stichting's bestuur with its reason. The database returns
/// the vereniging to the status it had before the suspension in the same transaction as the audit
/// record.
pub async fn destroy(
    session: Session,
    vereniging: AdminVereniging,
    inertia: Inertia,
    Valid(lift): Valid<LiftSuspension>,
) -> laravel::Result<Redirect> {
    let admin = Admin::of(&session)?;
    laravel::abort_if(!admin.role.decides(), 403)?;
    if vereniging.status == VerenigingStatus::Suspended {
        create!(AdminAuditRecord {
            actor: &admin.sub,
            role: admin.role,
            action: AdminAction::SuspensionLifted,
            vereniging_id: vereniging.id,
            ..lift
        })
        .await?;
        inertia.flash("changed", true);
    }

    Ok(redirect!(verenigingen::show, vereniging.id))
}
