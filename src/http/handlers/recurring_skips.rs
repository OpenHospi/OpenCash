// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Overslaan: the due booking of a recurring booking that the penningmeester does not post.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{RecurringBooking, RecurringBookingId, User};

/// Moves the recurring booking to its next date without posting the due one.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<RecurringBookingId>,
) -> laravel::Result<Redirect> {
    RecurringBooking::of(&user, id)
        .await?
        .skip(&user, "POST /boekingen/terugkerend/{recurring}/overslaan")
        .await?;

    Ok(Redirect::back())
}
