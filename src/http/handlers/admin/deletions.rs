// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::validation::ValidatesRequest;

use crate::http::handlers::admin::verenigingen;
use crate::models::{Admin, AdminAction, AdminAuditRecord, AdminVereniging};

#[laravel::input]
pub struct StartDeletion {
    /// The admin checked that no order to preserve the vereniging's data runs.
    #[validate(accepted.message("preservationOrder"))]
    no_preservation_order: bool,
}

// Another role gets a 403 before its input is read.
impl ValidatesRequest for StartDeletion {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        Ok(Admin::of(request.session()?)?.role.decides())
    }
}

/// Records that the stichting's bestuur started the deletion of a vereniging, after its person
/// checked that no preservation order runs, for a vereniging that is leaving OpenCash. The deletion
/// itself runs from that record (#104).
// NOTE: docs/ARCHITECTURE.md 4.11 and 4.14: a person starts every deletion, and never while a
// preservation order runs.
pub async fn store(
    session: Session,
    vereniging: AdminVereniging,
    inertia: Inertia,
    Valid(_): Valid<StartDeletion>,
) -> laravel::Result<Redirect> {
    let admin = Admin::of(&session)?;
    // The database refuses it too (`admin_audit_records_deletion_started`).
    laravel::abort_if(!vereniging.leaving || vereniging.held, 409)?;
    AdminAuditRecord::record(&admin, AdminAction::DeletionStarted, Some(vereniging.id)).await?;
    inertia.flash("changed", true);

    Ok(redirect!(verenigingen::show, vereniging.id))
}
