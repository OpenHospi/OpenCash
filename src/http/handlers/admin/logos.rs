// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::config::admin::AdminDashboard;
use crate::http::handlers::document_pages::HEADERS;
use crate::models::{Admin, AdminLogo, AdminVereniging};

/// Lists the logos that wait for the team's decision, the oldest first, each with its vereniging's
/// name.
pub async fn index(session: Session, dashboard: Section<AdminDashboard>) -> laravel::Result<Page> {
    let admin = Admin::of(&session)?;
    let logos: Vec<_> = AdminLogo::query()
        .order_by(AdminLogo::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|logo| {
            json!({
                "id": logo.id,
                "vereniging": logo.vereniging_id,
                "name": logo.name,
                "uploadedAt": logo.uploaded_at,
            })
        })
        .collect();

    Ok(inertia::render(
        "Admin/Logos",
        props! {
            base => dashboard.base(),
            admin => admin.shown(),
            pendingCount => AdminVereniging::pending_count().await?,
            logoCount => logos.len(),
            logos => logos,
        },
    ))
}

/// Serves a logo that waits for the team's decision.
pub async fn show(session: Session, logo: AdminLogo) -> laravel::Result<Response> {
    Admin::of(&session)?;

    Ok(logo
        .image
        .with_headers(HEADERS)
        .with_header("content-type", "image/webp")
        .into_response())
}
