// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::http::handlers::admin::logos;
use crate::models::{Admin, AdminAuditRecord, AdminLogo};

/// Approves a logo: the sign-in list shows it from now on, in place of the one approved before.
// NOTE: docs/ARCHITECTURE.md 4.3: a person of the team decides; support and the bestuur both may.
pub async fn store(session: Session, logo: AdminLogo, inertia: Inertia) -> laravel::Result<Redirect> {
    let admin = Admin::of(&session)?;
    AdminAuditRecord::decide_logo(&admin, &logo, None).await?;
    inertia.flash("changed", true);

    Ok(redirect!(logos::index))
}
