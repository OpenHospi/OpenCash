// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's mark that they saw what the bank changed in a booked line.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{BankLine, BankLineId, User};

/// Marks the bank's changes of the line as seen, which takes the warning off Te verwerken.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(line): Params<BankLineId>,
) -> laravel::Result<Redirect> {
    BankLine::see_bank_changes(&user, "POST /te-verwerken/{line}/bankwijziging", line).await?;

    Ok(Redirect::back())
}
