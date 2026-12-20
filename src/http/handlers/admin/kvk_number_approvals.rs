// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::http::handlers::admin::aanmeldingen;
use crate::models::{Admin, AdminAuditRecord, AdminKvkNumberRequest};

/// Approves a vereniging's request for its KvK number: the number takes effect, and the bestuur
/// hears it by mail.
// NOTE: decision on #1205 (owner, 2026-12-20); docs/ARCHITECTURE.md 4.3: support and the bestuur
// both decide, as on a signup.
pub async fn store(session: Session, request: AdminKvkNumberRequest, inertia: Inertia) -> laravel::Result<Redirect> {
    let admin = Admin::of(&session)?;
    AdminAuditRecord::decide_kvk_number(&admin, &request, None).await?;
    inertia.flash("changed", true);

    Ok(redirect!(aanmeldingen::index))
}
