// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's reopening of a closed boekjaar, with a reason the bestuur receives
//! (docs/ARCHITECTURE.md 4.12).

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{Boekjaar, BoekjaarId, BoekjaarPolicy, User};

/// Why the penningmeester opens a closed boekjaar again.
#[laravel::input]
#[validate(authorize(BoekjaarPolicy::manage))]
pub struct Reopening {
    #[validate(required.message("reopenReason"), max_length(500).message("descriptionLength"))]
    reason: String,
}

/// Opens the boekjaar again until the ALV adopts it.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<BoekjaarId>,
    Valid(input): Valid<Reopening>,
) -> laravel::Result<Redirect> {
    Boekjaar::reopen(&user, id, &input.reason).await?;

    Ok(Redirect::back())
}
