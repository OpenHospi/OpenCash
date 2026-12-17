// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's threshold at which OpenCash warns that a kostenplaats nears its budget.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{User, Vereniging};

#[laravel::input]
#[validate(authenticated)]
pub struct Threshold {
    #[validate(
        required.message("budgetWarningPercent"),
        min_value(1).message("budgetWarningPercent"),
        max_value(100).message("budgetWarningPercent")
    )]
    percent: i16,
}

/// Sets the share of its begrote lasten at which a kostenplaats gets a warning.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<Threshold>,
) -> laravel::Result<Redirect> {
    Vereniging::set_budget_warning_percent(&user, input.percent).await?;

    Ok(Redirect::back())
}
