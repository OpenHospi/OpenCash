// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The end date of a vereniging that leaves OpenCash (docs/ARCHITECTURE.md 4.11).

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;

use crate::models::{LeaveError, LeavePolicy, User, Vereniging};

#[laravel::input]
#[validate(authorize(LeavePolicy::leave))]
pub struct Leaving {
    #[validate(required.message("date"))]
    leaves_on: Date,
    /// The bestuur confirms that the vereniging keeps its administratie itself.
    // NOTE: verwerkersovereenkomst art. 15 lid 3; BW 2:10 lid 3 and AWR art. 52 lid 4.
    #[validate(accepted.message("bewaarplicht"))]
    #[serde(default)]
    bewaarplicht: bool,
}

/// Sets or moves the last day everything works.
pub async fn update(
    Authenticated(actor): Authenticated<User>,
    Valid(input): Valid<Leaving>,
) -> laravel::Result<Redirect> {
    match Vereniging::leave(&actor, input.leaves_on).await {
        Ok(()) => Ok(Redirect::back()),
        Err(error) if matches!(error.downcast_ref(), Some(LeaveError::Past)) => invalid!(leaves_on => "leavePast"),
        Err(error) if matches!(error.downcast_ref(), Some(LeaveError::Passed)) => invalid!(leaves_on => "leavePassed"),
        Err(error) => Err(error),
    }
}
