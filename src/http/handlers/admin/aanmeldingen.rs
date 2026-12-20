// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::config::admin::AdminDashboard;
use crate::models::{
    Admin, AdminKvkNumberRequest, AdminLogo, AdminQuestion, AdminVereniging, Signup, VerenigingStatus,
};

/// Lists the review queue, the pending verenigingen with the metadata of their signup and the KvK
/// numbers verenigingen ask for later, under the switch that opens and closes the signup.
pub async fn index(session: Session, dashboard: Section<AdminDashboard>) -> laravel::Result<Page> {
    let admin = Admin::of(&session)?;
    let mut pending = AdminVereniging::query()
        .filter(AdminVereniging::status.eq(VerenigingStatus::Pending))
        .get()
        .await?;
    // NOTE: docs/ARCHITECTURE.md 4.3: the fast lane comes first, then the oldest signup.
    pending.sort_by_key(|vereniging| (vereniging.fast_lane != Some(true), vereniging.submitted_at));
    // The last question of each signup tells whether the team waits for an answer or reads one.
    let mut questions = serde_json::Map::new();
    for question in AdminQuestion::query()
        .filter(AdminQuestion::vereniging_id.is_in(pending.iter().map(|vereniging| vereniging.id)))
        .order_by(AdminQuestion::record_id.asc())
        .get()
        .await?
    {
        let state = if question.answer.is_some() { "answered" } else { "open" };
        questions.insert(i64::from(question.vereniging_id).to_string(), state.into());
    }

    Ok(inertia::render(
        "Admin/Aanmeldingen",
        props! {
            base => dashboard.base(),
            admin => admin.shown(),
            pendingCount => pending.len(),
            logoCount => AdminLogo::query().count().await?,
            signupsOpen => Signup::are_open().await?,
            pending => pending,
            questions => questions,
            kvkRequests => AdminKvkNumberRequest::queue().await?,
        },
    ))
}
