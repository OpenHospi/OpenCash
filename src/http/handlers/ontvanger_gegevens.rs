// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The address and date of birth of a person the overview of uitbetalingen aan derden names.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{Ontvanger, OntvangerId, UbdDetails, User};

/// Records the address and date of birth of the person.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<OntvangerId>,
    Valid(details): Valid<UbdDetails>,
) -> laravel::Result<Redirect> {
    Ontvanger::set_ubd_details(&user, id, details).await?;

    Ok(Redirect::back())
}
