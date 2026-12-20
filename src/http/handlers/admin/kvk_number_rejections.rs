// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::http::handlers::admin::aanmeldingen;
use crate::models::{Admin, AdminAuditRecord, AdminKvkNumberRequest};

#[laravel::input]
#[validate(anyone)]
pub struct Rejection {
    #[validate(required.message("kvkReason"), max_length(500).message("descriptionLength"))]
    reason: String,
}

/// Rejects a vereniging's request for its KvK number with a reason. The vereniging keeps no number,
/// sees the reason in its settings, may ask again, and the bestuur hears it by mail once.
// NOTE: docs/ARCHITECTURE.md 4.3: the reason holds no personal data, as it lies beside the admin log.
pub async fn store(
    session: Session,
    request: AdminKvkNumberRequest,
    inertia: Inertia,
    Valid(input): Valid<Rejection>,
) -> laravel::Result<Redirect> {
    let admin = Admin::of(&session)?;
    AdminAuditRecord::decide_kvk_number(&admin, &request, Some(input.reason.trim())).await?;
    inertia.flash("changed", true);

    Ok(redirect!(aanmeldingen::index))
}
