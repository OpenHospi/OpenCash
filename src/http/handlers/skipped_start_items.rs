// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The items of the "Aan de slag" list the penningmeester skips, and showing them again.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{StartItem, User, Vereniging};

/// The item to skip.
#[laravel::input]
#[validate(anyone)]
pub struct Skip {
    #[validate(required.message("startItem"))]
    item: StartItem,
}

/// Skips an item, which then no longer keeps the list open.
pub async fn store(Authenticated(actor): Authenticated<User>, Valid(input): Valid<Skip>) -> laravel::Result<Redirect> {
    Vereniging::skip_start_item(&actor, input.item).await?;

    Ok(Redirect::back())
}

/// Shows every skipped item again.
pub async fn destroy(Authenticated(actor): Authenticated<User>) -> laravel::Result<Redirect> {
    Vereniging::show_start_items(&actor).await?;

    Ok(Redirect::back())
}
