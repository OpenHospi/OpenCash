// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::config::admin::AdminDashboard;
use crate::models::{Admin, AdminAction, AdminAuditRecord, AdminVereniging, VerenigingStatus};

/// Lists the verenigingen: the review queue of pending ones first, then every other, with their
/// metadata only.
pub async fn index(session: Session, dashboard: Section<AdminDashboard>) -> laravel::Result<Page> {
    let admin = Admin::of(&session)?;
    let verenigingen = AdminVereniging::query()
        .order_by(AdminVereniging::id.asc())
        .get()
        .await?;
    let (mut pending, others): (Vec<_>, Vec<_>) = verenigingen
        .into_iter()
        .partition(|vereniging| vereniging.status == VerenigingStatus::Pending);
    // NOTE: docs/ARCHITECTURE.md 4.3: the fast lane comes first, then the oldest signup.
    pending.sort_by_key(|vereniging| (vereniging.fast_lane != Some(true), vereniging.submitted_at));

    Ok(inertia::render(
        "Admin/Verenigingen",
        props! { base => dashboard.base(), admin => admin.shown(), pending => pending, others => others },
    ))
}

/// Shows the metadata of one vereniging with its signup, the applicant's name only for a claim,
/// and records that the admin opened it.
pub async fn show(
    session: Session,
    dashboard: Section<AdminDashboard>,
    vereniging: AdminVereniging,
) -> laravel::Result<Page> {
    let admin = Admin::of(&session)?;
    AdminAuditRecord::record(&admin, AdminAction::VerenigingViewed, Some(vereniging.id)).await?;
    let deletion = AdminAuditRecord::query()
        .filter(AdminAuditRecord::vereniging_id.eq(vereniging.id))
        .filter(AdminAuditRecord::action.eq(AdminAction::DeletionStarted))
        .first()
        .await?
        .map(|record| record.at);

    Ok(inertia::render(
        "Admin/Vereniging",
        props! {
            base => dashboard.base(),
            admin => admin.shown(),
            applicant => vereniging.applicant.as_deref(),
            vereniging => vereniging,
            deletionStartedAt => deletion,
        },
    ))
}
