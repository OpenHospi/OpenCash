// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! What the vereniging records about a calendar year for the vrijwilligersregeling.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{RegelingJaar, User, YearChoice};

/// Records the ground for the regeling and whether the vereniging is inhoudingsplichtig.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(choice): Valid<YearChoice>,
) -> laravel::Result<Redirect> {
    RegelingJaar::set(&user, choice).await?;

    Ok(Redirect::back())
}
