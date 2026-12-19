// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The record of a bestuurswissel (docs/ARCHITECTURE.md 4.9).

use laravel::auth::Authenticated;
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::time::civil::Date;

use crate::http::handlers::users;
use crate::models::{Bestuurswissel, RolePolicy, User};

/// The date of the ALV that chose the new bestuur.
#[laravel::input]
#[validate(authorize(RolePolicy::change))]
pub struct Wissel {
    #[validate(required.message("date"))]
    alv_on: Date,
}

/// Records a bestuurswissel and shows who has access now.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    inertia: Inertia,
    Valid(input): Valid<Wissel>,
) -> laravel::Result<Redirect> {
    Bestuurswissel::record(&user, input.alv_on).await?;
    inertia.flash("wissel", true);

    Ok(redirect!(users::index))
}
