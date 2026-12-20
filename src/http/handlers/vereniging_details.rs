// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Vereniging: the name and the address for notices the bestuur changes, and
//! the KvK number, which only the OpenCash team changes.

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;

use crate::models::{RolePolicy, User, Vereniging, VerenigingPolicy};

#[laravel::input]
#[validate(authorize(VerenigingPolicy::update))]
pub struct Details {
    #[validate(required.message("name"), max_length(200).message("name"))]
    name: String,
    #[transform(lowercase)]
    #[validate(required.message("email"), email.message("email"), max_length(254).message("email"))]
    notices: String,
}

/// Shows the vereniging's details to every role that sees its settings, editable by the bestuur.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(RolePolicy::view, ()).await?;
    let vereniging = Vereniging::find_or_fail(user.vereniging_id).await?;

    Ok(inertia::render(
        "Settings/Vereniging",
        props! {
            name => vereniging.name.clone(),
            kvk => vereniging.kvk_number.clone(),
            notices => vereniging.decrypt_role_address().await?,
            canEdit => user.can(VerenigingPolicy::update, ()).await?,
        },
    ))
}

/// Changes the name and the address for notices; every bestuurslid hears of it.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    inertia: Inertia,
    Valid(input): Valid<Details>,
) -> laravel::Result<Redirect> {
    if Vereniging::change_details(&user, input.name.trim(), input.notices.trim()).await? {
        inertia.flash("changed", true);
    }

    Ok(redirect!(index))
}
