// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::http::handlers::admin::verenigingen;
use crate::models::{Admin, AdminAction, AdminAuditRecord, AdminVereniging, VerenigingStatus};

#[laravel::input]
#[validate(anyone)]
pub struct Question {
    #[validate(required.message("reviewQuestion"), max_length(500).message("descriptionLength"))]
    question: String,
}

/// Asks a pending vereniging a question. The vereniging stays pending, sees the question in its
/// banner and hears it by mail; the penningmeester answers in the app.
// NOTE: docs/ARCHITECTURE.md 4.3: the question holds no personal data, as it lies in the admin log.
pub async fn store(
    session: Session,
    vereniging: AdminVereniging,
    inertia: Inertia,
    Valid(input): Valid<Question>,
) -> laravel::Result<Redirect> {
    let admin = Admin::of(&session)?;
    laravel::abort_if(vereniging.status != VerenigingStatus::Pending, 409)?;
    AdminAuditRecord::decide(&admin, AdminAction::QuestionAsked, vereniging.id, &input.question, None).await?;
    inertia.flash("changed", true);

    Ok(redirect!(verenigingen::show, vereniging.id))
}
