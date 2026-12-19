// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::config::admin::AdminDashboard;
use crate::models::{Admin, AdminVereniging, VerenigingStatus};

/// Lists the review queue: the pending verenigingen with the metadata of their signup.
pub async fn index(session: Session, dashboard: Section<AdminDashboard>) -> laravel::Result<Page> {
    let admin = Admin::of(&session)?;
    let mut pending = AdminVereniging::query()
        .filter(AdminVereniging::status.eq(VerenigingStatus::Pending))
        .get()
        .await?;
    // NOTE: docs/ARCHITECTURE.md 4.3: the fast lane comes first, then the oldest signup.
    pending.sort_by_key(|vereniging| (vereniging.fast_lane != Some(true), vereniging.submitted_at));

    Ok(inertia::render(
        "Admin/Aanmeldingen",
        props! {
            base => dashboard.base(),
            admin => admin.shown(),
            pendingCount => pending.len(),
            pending => pending,
        },
    ))
}
