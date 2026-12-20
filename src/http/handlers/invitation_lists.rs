// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A pasted list or CSV of e-mail addresses, one invitation without a role each, for a vereniging
//! while no domain switch lets everyone at a domain in.

use laravel::auth::Authenticated;
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::users;
use crate::models::{AddressList, Invitation, ListError, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewList {
    #[validate(required.message("required"), max_length(100_000).message("listLength"))]
    addresses: String,
}

/// Invites every address of the list, or none when the list is refused.
pub async fn store(
    Authenticated(actor): Authenticated<User>,
    inertia: Inertia,
    Valid(input): Valid<NewList>,
) -> laravel::Result<Redirect> {
    let refused = |error: ListError| match error {
        ListError::Empty => "required".to_owned(),
        ListError::Malformed { line } => format!("addressLine|{line}"),
        ListError::TooLong { room } => format!("listTooLong|{room}"),
    };
    let list = match AddressList::parse(&input.addresses) {
        Ok(list) => list,
        Err(error) => invalid!(addresses => refused(error)),
    };
    match Invitation::send_list(&actor, &list).await {
        Ok(sent) => {
            inertia.flash("invited", sent);
            Ok(redirect!(users::index))
        }
        Err(error) => match error.downcast_ref::<ListError>() {
            Some(&refusal) => invalid!(addresses => refused(refusal)),
            None => Err(error),
        },
    }
}
