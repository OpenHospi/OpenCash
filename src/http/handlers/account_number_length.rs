// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's choice of a longer account number, which renumbers every account
//! (docs/ARCHITECTURE.md 4.8).

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{User, Vereniging};

#[laravel::input]
#[validate(authenticated)]
pub struct Length {
    #[validate(
        required.message("required"),
        min_value(4).message("accountNumberLength"),
        max_value(6).message("accountNumberLength")
    )]
    length: i16,
}

/// Lengthens every account number by adding zeros on the right.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<Length>,
) -> laravel::Result<Redirect> {
    Vereniging::lengthen_account_numbers(&user, input.length).await?;

    Ok(Redirect::back())
}
