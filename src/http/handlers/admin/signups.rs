// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The team's switch that opens and closes the signup of new verenigingen.

use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::http::handlers::admin::aanmeldingen;
use crate::models::{Admin, AdminAction, AdminAuditRecord, Signup};

#[laravel::input]
#[validate(anyone)]
pub struct Switch {
    open: bool,
}

/// Opens or closes the signup. The audit record is the change: the database sets the switch in
/// the same transaction, so who changed it and when is always in the admin log.
// NOTE: owner, 2026-12-20 (#1159): the OpenCash team opens the signup at go-live.
pub async fn update(session: Session, inertia: Inertia, Valid(input): Valid<Switch>) -> laravel::Result<Redirect> {
    let admin = Admin::of(&session)?;
    if input.open != Signup::are_open().await? {
        let action = if input.open {
            AdminAction::SignupsOpened
        } else {
            AdminAction::SignupsClosed
        };
        AdminAuditRecord::record(&admin, action, None).await?;
        inertia.flash("changed", true);
    }

    Ok(redirect!(aanmeldingen::index))
}
