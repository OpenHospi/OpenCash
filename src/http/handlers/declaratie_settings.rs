// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Declaraties: the days after its expense within which a declaratie is on
//! time (docs/ARCHITECTURE.md 4.5).

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::handlers::home;
use crate::models::{Declaratie, LedgerPolicy, RolePolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Deadline {
    #[validate(required.message("deadlineDays"), min_value(1).message("deadlineDays"))]
    days: i16,
}

/// Shows the deadline, which the penningmeester changes.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;

    Ok(inertia::render(
        "Settings/Declaraties",
        props! {
            shell => home::shell(&user).await?,
            canViewUsers => user.can(RolePolicy::view, ()).await?,
            canConfigure => user.can(LedgerPolicy::configure, ()).await?,
            deadlineDays => Declaratie::deadline_days(user.vereniging_id).await?,
        },
    ))
}

/// Sets the deadline.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<Deadline>,
) -> laravel::Result<Redirect> {
    Declaratie::set_deadline_days(&user, input.days).await?;

    Ok(Redirect::back())
}
