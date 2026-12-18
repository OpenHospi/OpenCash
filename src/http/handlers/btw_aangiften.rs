// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's mark that a btw tijdvak is aangegeven, and its removal.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::time::civil::Date;

use crate::http::handlers::fiscal_status;
use crate::models::{BoekjaarPolicy, BtwAangifte, BtwAangifteId, User};

#[laravel::input]
#[validate(authorize(BoekjaarPolicy::manage))]
pub struct NewAangifte {
    /// The first day of the tijdvak.
    #[validate(required.message("btwTijdvak"))]
    tijdvak: Date,
    #[validate(required.message("aangegevenOn"))]
    aangegeven_on: Date,
}

/// Marks a tijdvak as aangegeven on the date the penningmeester gives.
pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Valid(input): Valid<NewAangifte>,
) -> laravel::Result<Redirect> {
    BtwAangifte::mark(&actor, input.tijdvak, input.aangegeven_on).await?;

    Ok(redirect!(fiscal_status::show))
}

/// Takes the mark off a tijdvak.
pub async fn destroy(
    Authenticated(actor): Authenticated<User>,
    Params(aangifte): Params<BtwAangifteId>,
) -> laravel::Result<Redirect> {
    BtwAangifte::unmark(&actor, aangifte).await?;

    Ok(redirect!(fiscal_status::show))
}
