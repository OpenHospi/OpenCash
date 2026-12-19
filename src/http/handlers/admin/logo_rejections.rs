// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::http::handlers::admin::logos;
use crate::models::{Admin, AdminAuditRecord, AdminLogo};

#[laravel::input]
#[validate(anyone)]
pub struct Rejection {
    #[validate(required.message("logoReason"), max_length(500).message("descriptionLength"))]
    reason: String,
}

/// Rejects a logo with a reason. The vereniging keeps the logo approved before, if any, sees the
/// reason in its settings and the bestuur hears it by mail once.
// NOTE: docs/ARCHITECTURE.md 4.3: the reason holds no personal data, as it lies beside the admin log.
pub async fn store(
    session: Session,
    logo: AdminLogo,
    inertia: Inertia,
    Valid(input): Valid<Rejection>,
) -> laravel::Result<Redirect> {
    let admin = Admin::of(&session)?;
    AdminAuditRecord::decide_logo(&admin, &logo, Some(input.reason.trim())).await?;
    inertia.flash("changed", true);

    Ok(redirect!(logos::index))
}
