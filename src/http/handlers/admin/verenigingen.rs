// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::config::admin::AdminDashboard;
use crate::models::{
    Admin, AdminAction, AdminAuditRecord, AdminLogo, AdminQuestion, AdminTakeoverRequest, AdminVereniging,
    VerenigingStatus,
};

/// Lists every vereniging past its signup, with its metadata only; the signups waiting for review
/// are on the Aanmeldingen page.
pub async fn index(session: Session, dashboard: Section<AdminDashboard>) -> laravel::Result<Page> {
    let admin = Admin::of(&session)?;
    let verenigingen = AdminVereniging::query()
        .filter(AdminVereniging::status.ne(VerenigingStatus::Pending))
        .order_by(AdminVereniging::id.asc())
        .get()
        .await?;

    Ok(inertia::render(
        "Admin/Verenigingen",
        props! {
            base => dashboard.base(),
            admin => admin.shown(),
            pendingCount => AdminVereniging::pending_count().await?,
            logoCount => AdminLogo::query().count().await?,
            verenigingen => verenigingen,
        },
    ))
}

/// Shows the metadata of one vereniging with its signup, and records that the admin opened it.
pub async fn show(
    session: Session,
    dashboard: Section<AdminDashboard>,
    vereniging: AdminVereniging,
) -> laravel::Result<Page> {
    let admin = Admin::of(&session)?;
    AdminAuditRecord::record(&admin, AdminAction::VerenigingViewed, Some(vereniging.id)).await?;
    let takeover = AdminTakeoverRequest::last(vereniging.id).await?;
    let questions = AdminQuestion::query()
        .filter(AdminQuestion::vereniging_id.eq(vereniging.id))
        .order_by(AdminQuestion::record_id.asc())
        .get()
        .await?;

    Ok(inertia::render(
        "Admin/Vereniging",
        props! {
            base => dashboard.base(),
            admin => admin.shown(),
            pendingCount => AdminVereniging::pending_count().await?,
            logoCount => AdminLogo::query().count().await?,
            vereniging => vereniging,
            takeover => takeover,
            questions => questions,
        },
    ))
}
