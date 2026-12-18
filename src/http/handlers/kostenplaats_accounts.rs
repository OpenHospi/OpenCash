// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester links a kostenplaats to its own kas and bank accounts (docs/ARCHITECTURE.md
//! 4.5).

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{AccountId, Kostenplaats, KostenplaatsId, User};

#[laravel::input]
#[validate(authenticated)]
pub struct OwnAccounts {
    /// Every account the kostenplaats owns; an account left out is unlinked.
    #[serde(default)]
    #[validate(max_items(100).message("ownAccount"))]
    accounts: Vec<AccountId>,
}

/// Links the kostenplaats to the accounts given and unlinks the others.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<KostenplaatsId>,
    Valid(input): Valid<OwnAccounts>,
) -> laravel::Result<Redirect> {
    Kostenplaats::of(&user, id)
        .await?
        .own_accounts(&user, &input.accounts)
        .await?;

    Ok(Redirect::back())
}
