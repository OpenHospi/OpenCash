// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The tick on a point of the year-end checklist (docs/ARCHITECTURE.md 4.12).

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{BoekjaarId, BoekjaarPolicy, CheckItem, User, YearEndCheck};

/// Whether the point is done.
#[laravel::input]
#[validate(authorize(BoekjaarPolicy::manage))]
pub struct Tick {
    ticked: bool,
}

/// Ticks the point, or takes the tick off.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params((boekjaar, item)): Params<(BoekjaarId, CheckItem)>,
    Valid(input): Valid<Tick>,
) -> laravel::Result<Redirect> {
    YearEndCheck::set(&user, boekjaar, item, input.ticked).await?;

    Ok(Redirect::back())
}
