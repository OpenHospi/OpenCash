// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The recovery of an account that lost every passkey: the e-mail address and a recovery code
//! first.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::handlers::account_recovery_code;
use crate::models::Recovery;

pub(crate) const RECOVERY: &str = "account_recovery";

/// The address and the recovery code that start a recovery.
#[laravel::input]
#[validate(anyone)]
pub struct StartRecovery {
    #[transform(lowercase)]
    #[validate(required.message("email"), email.message("email"), max_length(254).message("email"))]
    email: String,
    #[validate(required.message("recoveryCode"), max_length(64).message("recoveryCode"))]
    code: String,
}

/// Shows the form that asks for the e-mail address and a recovery code.
pub async fn show() -> Page {
    inertia::render("Auth/Recover", props! {})
}

/// Starts the recovery and goes on to the e-mailed code, whether or not the address is known and a
/// recovery code matched.
pub async fn store(session: Session, Valid(input): Valid<StartRecovery>) -> laravel::Result<Redirect> {
    session.put(RECOVERY, Recovery::start(&input.email, &input.code).await?);

    Ok(redirect!(account_recovery_code::show))
}
