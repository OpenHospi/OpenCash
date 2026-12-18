// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A second bestuurslid's confirmation of the end date another proposed.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{LeaveError, LeavePolicy, User, Vereniging};

#[laravel::input]
#[validate(authorize(LeavePolicy::leave))]
pub struct Confirmation {
    /// The second bestuurslid confirms as well that the vereniging keeps its administratie itself.
    // NOTE: verwerkersovereenkomst art. 15 lid 3; BW 2:10 lid 3 and AWR art. 52 lid 4.
    #[validate(accepted.message("bewaarplicht"))]
    #[serde(default)]
    bewaarplicht: bool,
}

/// Confirms the proposed end date, which then holds.
pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Valid(_): Valid<Confirmation>,
) -> laravel::Result<Redirect> {
    match Vereniging::confirm_leaving(&actor).await {
        Ok(()) => Ok(Redirect::back()),
        Err(error) if matches!(error.downcast_ref(), Some(LeaveError::Past)) => invalid!(leaves_on => "leavePast"),
        Err(error) if matches!(error.downcast_ref(), Some(LeaveError::Passed)) => invalid!(leaves_on => "leavePassed"),
        Err(error) => Err(error),
    }
}
