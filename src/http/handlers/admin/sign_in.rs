// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;

use crate::config::admin::AdminDashboard;
use crate::models::{Admin, AdminAction, AdminAuditRecord};

/// Shows the admin sign-in page, with its one way in: OpenHospi's Google Workspace. Without its
/// settings the page says that admin sign-in is off.
pub async fn show(dashboard: Section<AdminDashboard>) -> Page {
    inertia::render(
        "Admin/SignIn",
        props! { base => dashboard.base(), enabled => dashboard.workspace().is_some() },
    )
}

/// Signs the admin out and ends the session on the server.
pub async fn destroy(session: Session, inertia: Inertia) -> laravel::Result<Redirect> {
    let admin = Admin::of(&session)?;
    AdminAuditRecord::record(&admin, AdminAction::SignedOut, None).await?;
    session.invalidate()?;
    inertia.clear_history();

    Ok(redirect!(show))
}
