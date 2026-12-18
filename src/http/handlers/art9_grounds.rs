// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The ground of AVG art. 9 lid 2 a bestuurslid records for the vereniging (#607).

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{Art9Ground, User, Vereniging};

#[laravel::input]
#[validate(authenticated)]
pub struct Ground {
    #[validate(required.message("art9GroundChoice"))]
    ground: Art9Ground,
}

/// Records the ground with the bestuurslid and the time.
pub async fn store(Authenticated(user): Authenticated<User>, Valid(input): Valid<Ground>) -> laravel::Result<Redirect> {
    Vereniging::record_art9_ground(&user, input.ground).await?;

    Ok(Redirect::back())
}
