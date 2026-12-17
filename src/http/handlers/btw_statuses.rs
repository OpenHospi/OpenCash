// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A row of the btw status, from its ingangsdatum on.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::time::civil::Date;

use crate::http::handlers::fiscal_status;
use crate::models::{BoekjaarPolicy, BtwPlicht, BtwStatus, User};

#[laravel::input]
#[validate(authorize(BoekjaarPolicy::manage))]
pub struct NewBtwStatus {
    #[validate(required.message("ingangsdatum"))]
    ingangsdatum: Date,
    #[validate(one_of([BtwPlicht::BtwPlichtig, BtwPlicht::Kor, BtwPlicht::NietBtwPlichtig]).message("btwStatus"))]
    status: BtwPlicht,
}

/// Sets the btw status from a date on.
pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Valid(input): Valid<NewBtwStatus>,
) -> laravel::Result<Redirect> {
    BtwStatus::set(&actor, input.ingangsdatum, input.status).await?;

    Ok(redirect!(fiscal_status::show))
}
