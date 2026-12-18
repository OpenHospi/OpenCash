// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The vaststelling of a closed boekjaar's jaarstukken by the ALV, which makes it final
//! (docs/ARCHITECTURE.md 4.12).

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;

use crate::http::handlers::boekjaren::refused_by_check;
use crate::models::{Boekjaar, BoekjaarId, BoekjaarPolicy, User};

/// The date of the ALV that adopted the jaarstukken.
#[laravel::input]
#[validate(authorize(BoekjaarPolicy::manage))]
pub struct Adoption {
    #[validate(required.message("alvOn"))]
    alv_on: Date,
}

/// Records the vaststelling on the date of the ALV.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<BoekjaarId>,
    Valid(input): Valid<Adoption>,
) -> laravel::Result<Redirect> {
    match Boekjaar::vaststellen(&user, id, input.alv_on).await {
        Ok(()) => Ok(Redirect::back()),
        // NOTE: BW 2:48 lid 1: the ALV adopts the jaarstukken after the boekjaar, so the
        // database refuses an ALV on or before its last day.
        Err(error) if refused_by_check(&error) => invalid!(alv_on => "alvOn"),
        Err(error) => Err(error),
    }
}
