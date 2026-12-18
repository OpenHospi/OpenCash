// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The deduction ratio of a boekjaar that the penningmeester sets for the herziening.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Boekjaar, BoekjaarId, HerzieningRatio, RatioBasis, RatioError, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Ratio {
    boekjaar: BoekjaarId,
    basis: RatioBasis,
    #[validate(min_value(0).message("ratioPercentage"), max_value(100).message("ratioPercentage"))]
    percentage: i16,
    #[validate(max_length(500).message("descriptionLength"))]
    reason: Option<String>,
}

/// Sets the ratio of a basis in a boekjaar of the vereniging.
pub async fn update(Authenticated(user): Authenticated<User>, Valid(input): Valid<Ratio>) -> laravel::Result<Redirect> {
    let boekjaar = Boekjaar::query()
        .filter(Boekjaar::vereniging_id.eq(user.vereniging_id) & Boekjaar::id.eq(input.boekjaar))
        .first_or_fail()
        .await?;
    let set = HerzieningRatio::set(&user, &boekjaar, input.basis, input.percentage, input.reason.as_deref()).await;
    if set
        .as_ref()
        .err()
        .and_then(|error| error.downcast_ref::<RatioError>())
        .is_some()
    {
        invalid!(reason => "ratioReason");
    }
    set?;

    Ok(Redirect::back())
}
