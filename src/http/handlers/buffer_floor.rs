// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's floor of the algemene reserve, below which the balans warns.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{User, Vereniging};

#[laravel::input]
#[validate(authenticated)]
pub struct Floor {
    /// The floor in cents; none clears it.
    #[validate(min_value(0).message("bufferFloor"))]
    cents: Option<i64>,
}

/// Sets or clears the floor of the algemene reserve.
pub async fn update(Authenticated(user): Authenticated<User>, Valid(input): Valid<Floor>) -> laravel::Result<Redirect> {
    Vereniging::set_buffer_floor(&user, input.cents).await?;

    Ok(Redirect::back())
}
