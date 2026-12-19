// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::validation::ValidatesRequest;

use crate::http::handlers::admin::verenigingen;
use crate::models::{Admin, AdminAction, AdminAuditRecord, AdminVereniging, VerenigingStatus};

#[laravel::input]
pub struct Reason {
    #[validate(required.message("adminReason"), max_length(500).message("descriptionLength"))]
    reason: String,
}

// NOTE: docs/ARCHITECTURE.md 4.1 and 4.4: only the bestuur suspends or lifts a suspension, so
// another role gets a 403 before its input is read.
impl ValidatesRequest for Reason {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        Ok(Admin::of(request.session()?)?.role.decides())
    }
}

/// Suspends a vereniging, a decision of the stichting's bestuur with its reason. The database sets
/// the status in the same transaction as the audit record, and refuses a rejected vereniging.
pub async fn store(
    session: Session,
    vereniging: AdminVereniging,
    inertia: Inertia,
    Valid(suspension): Valid<Reason>,
) -> laravel::Result<Redirect> {
    let admin = Admin::of(&session)?;
    laravel::abort_if(vereniging.status == VerenigingStatus::Rejected, 409)?;
    if vereniging.status != VerenigingStatus::Suspended {
        AdminAuditRecord::decide(
            &admin,
            AdminAction::VerenigingSuspended,
            vereniging.id,
            &suspension.reason,
            None,
        )
        .await?;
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
    Valid(lift): Valid<Reason>,
) -> laravel::Result<Redirect> {
    let admin = Admin::of(&session)?;
    if vereniging.status == VerenigingStatus::Suspended {
        AdminAuditRecord::decide(&admin, AdminAction::SuspensionLifted, vereniging.id, &lift.reason, None).await?;
        inertia.flash("changed", true);
    }

    Ok(redirect!(verenigingen::show, vereniging.id))
}
