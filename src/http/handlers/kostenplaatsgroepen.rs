// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester names the groups of kostenplaatsen, one per range of a hundred.

use std::collections::{BTreeMap, HashMap};

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{Kostenplaatsgroep, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Groups {
    /// The name per first number of the range; a blank or missing name takes it away.
    #[validate(
        allowed_keys("100", "200", "300", "400", "500", "600", "700", "800", "900"),
        each(max_length(100).message("nameLength"))
    )]
    names: HashMap<String, Option<String>>,
}

/// Names the groups of kostenplaatsen.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<Groups>,
) -> laravel::Result<Redirect> {
    let names: BTreeMap<i16, String> = input
        .names
        .into_iter()
        .filter_map(|(start, name)| Some((start.parse().ok()?, name?)))
        .collect();
    Kostenplaatsgroep::name_all(&user, &names).await?;

    Ok(Redirect::back())
}
