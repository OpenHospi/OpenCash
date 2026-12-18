// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's confirmation of the move to a later RGS release, which applies when the
//! next boekjaar opens (docs/ARCHITECTURE.md 4.8).

use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Account, AccountId, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Confirmation {
    #[validate(required.message("required"))]
    version: String,
    /// The chosen RGS code per account id.
    codes: HashMap<String, String>,
}

/// Confirms the move with a code for every account the mapping leaves open.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<Confirmation>,
) -> laravel::Result<Redirect> {
    let mut chosen = HashMap::with_capacity(input.codes.len());
    for (id, code) in input.codes {
        let Ok(account) = id.parse::<AccountId>() else {
            invalid!(format!("codes.{id}") => "rgsCode");
        };
        chosen.insert(account, code);
    }
    if let Some(open) = Account::confirm_rgs_move(&user, &input.version, &chosen).await?.first() {
        invalid!(format!("codes.{}", open.id) => "required");
    }

    Ok(Redirect::back())
}
