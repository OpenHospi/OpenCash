// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Whether a bestuurslid may book.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::http::handlers::users;
use crate::models::{Role, User, UserId};

#[laravel::input]
#[validate(authenticated)]
pub struct BookingRight {
    may_book: bool,
}

/// Lets a bestuurslid book, or stops it.
pub async fn update(
    Authenticated(actor): Authenticated<User>,
    Params(user): Params<UserId>,
    Valid(input): Valid<BookingRight>,
) -> laravel::Result<Redirect> {
    Role::set_may_book(&actor, user, input.may_book).await?;

    Ok(redirect!(users::index))
}
