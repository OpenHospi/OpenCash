// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The warnings of the begroting: the share of its begrote lasten at which a kostenplaats gets a
//! warning, and the floor of the algemene reserve below which the balans warns. One for the
//! whole vereniging, set by the penningmeester.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{LedgerPolicy, User, Vereniging};

#[laravel::input]
#[validate(authorize(LedgerPolicy::configure))]
pub struct Warnings {
    #[validate(
        required.message("budgetWarningPercent"),
        min_value(1).message("budgetWarningPercent"),
        max_value(100).message("budgetWarningPercent")
    )]
    percent: i16,
    /// The floor in cents; none clears it.
    #[validate(min_value(0).message("bufferFloor"))]
    cents: Option<i64>,
}

/// Sets what changed of the two, so an unchanged one leaves no audit record.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<Warnings>,
) -> laravel::Result<Redirect> {
    let id = user.vereniging_id;
    if Vereniging::budget_warning_percent(id).await? != input.percent {
        Vereniging::set_budget_warning_percent(&user, input.percent).await?;
    }
    if Vereniging::buffer_floor(id).await? != input.cents {
        Vereniging::set_buffer_floor(&user, input.cents).await?;
    }

    Ok(Redirect::back())
}
