// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::http::handlers::admin::verenigingen;
use crate::models::{Admin, AdminAction, AdminAuditRecord, AdminVereniging, RejectionReason, VerenigingStatus};

#[laravel::input]
#[validate(anyone)]
pub struct Rejection {
    #[validate(required.message("rejectionReason"))]
    reason: RejectionReason,
    #[validate(max_length(2000).message("rejectionNoteLength"))]
    note: Option<String>,
}

/// Rejects a pending vereniging with a fixed reason and an optional note. The database makes it
/// read-only from today for the 30 days before its deletion; the app mails the bestuur the reason,
/// the note, the last day and that a bezwaar is a reply to the mail.
// NOTE: docs/ARCHITECTURE.md 4.3: a person rejects, never a check; the bestuur of the stichting
// decides a bezwaar by its own procedure.
pub async fn store(
    session: Session,
    vereniging: AdminVereniging,
    inertia: Inertia,
    Valid(input): Valid<Rejection>,
) -> laravel::Result<Redirect> {
    let admin = Admin::of(&session)?;
    laravel::abort_if(vereniging.status != VerenigingStatus::Pending, 409)?;
    let note = input.note.as_deref().map(str::trim).filter(|note| !note.is_empty());
    AdminAuditRecord::decide(
        &admin,
        AdminAction::VerenigingRejected,
        vereniging.id,
        input.reason.code(),
        note,
    )
    .await?;
    inertia.flash("changed", true);

    Ok(redirect!(verenigingen::show, vereniging.id))
}
