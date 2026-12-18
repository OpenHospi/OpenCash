// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The bestuur's answer whether membership of the vereniging reveals a special category (#607).

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{User, Vereniging};

#[laravel::input]
#[validate(authenticated)]
pub struct Answer {
    on: bool,
}

/// Changes the answer.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<Answer>,
) -> laravel::Result<Redirect> {
    Vereniging::answer_special_categories(&user, input.on).await?;

    Ok(Redirect::back())
}
