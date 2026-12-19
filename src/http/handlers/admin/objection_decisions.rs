// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::inertia::Inertia;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::http::handlers::admin::verenigingen;
use crate::models::{Admin, AdminAction, AdminAuditRecord, AdminVereniging};

/// How the stichting's bestuur decided a bezwaar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Upheld,
    Dismissed,
}

#[laravel::input]
#[validate(anyone)]
pub struct Decision {
    #[validate(required.message("objectionOutcome"))]
    outcome: Outcome,
}

/// Closes the running bezwaar. Upheld, the database makes the vereniging active and the app mails
/// the bestuur its approval; dismissed, the 30 days for the export count from today.
// NOTE: docs/ARCHITECTURE.md 4.3: the 30 days for export and bezwaar count from the final decision.
pub async fn store(
    session: Session,
    vereniging: AdminVereniging,
    inertia: Inertia,
    Valid(input): Valid<Decision>,
) -> laravel::Result<Redirect> {
    let admin = Admin::of(&session)?;
    laravel::abort_if(!admin.role.decides(), 403)?;
    laravel::abort_if(vereniging.objection_received_on.is_none(), 409)?;
    let action = match input.outcome {
        Outcome::Upheld => AdminAction::ObjectionUpheld,
        Outcome::Dismissed => AdminAction::ObjectionDismissed,
    };
    AdminAuditRecord::record(&admin, action, Some(vereniging.id)).await?;
    inertia.flash("changed", true);

    Ok(redirect!(verenigingen::show, vereniging.id))
}
