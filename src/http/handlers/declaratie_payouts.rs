// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's choice between a SEPA payment file and paying declaraties by hand.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{DeclaratiePayout, User, Vereniging};

#[laravel::input]
#[validate(authenticated)]
pub struct Payout {
    #[validate(required.message("required"), invalid = "required")]
    payout: DeclaratiePayout,
}

/// Sets how the vereniging pays its approved declaraties.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<Payout>,
) -> laravel::Result<Redirect> {
    Vereniging::set_payout(&user, input.payout).await?;

    Ok(Redirect::back())
}
