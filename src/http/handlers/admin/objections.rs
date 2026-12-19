// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A bezwaar against a rejection: the stichting's bestuur records the day it came in by mail, and
//! decides it by its own procedure, with four eyes (`docs/ARCHITECTURE.md` 4.3).

use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;

use crate::http::handlers::admin::verenigingen;
use crate::models::{Admin, AdminAuditRecord, AdminVereniging, VerenigingStatus, today};

#[laravel::input]
#[validate(anyone)]
pub struct Objection {
    #[validate(required.message("date"))]
    received_on: Date,
}

/// Records that a bezwaar against the rejection runs; the scheduled deletion skips the vereniging
/// until the bestuur decides it.
// NOTE: verwerkersovereenkomst artikel 15 lid 6: "Zolang jullie bezwaar loopt, verwijderen wij
// niets."
pub async fn store(
    session: Session,
    vereniging: AdminVereniging,
    inertia: Inertia,
    Valid(input): Valid<Objection>,
) -> laravel::Result<Redirect> {
    let admin = Admin::of(&session)?;
    laravel::abort_if(!admin.role.decides(), 403)?;
    laravel::abort_if(
        vereniging.status != VerenigingStatus::Rejected || vereniging.objection_received_on.is_some(),
        409,
    )?;
    if input.received_on > today()? {
        invalid!(received_on => "objectionFuture");
    }
    AdminAuditRecord::receive_objection(&admin, vereniging.id, input.received_on).await?;
    inertia.flash("changed", true);

    Ok(redirect!(verenigingen::show, vereniging.id))
}
