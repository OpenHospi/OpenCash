// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The recovery of an account that lost every passkey: the e-mail address and a recovery code
//! first.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::account_recovery_code;
use crate::http::handlers::language::Locale;
use crate::models::{Recovery, User, Vereniging};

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

/// Starts the recovery at every vereniging of the address and goes on to the e-mailed code, whether
/// or not a recovery code matched; an address OpenCash does not know is refused.
pub async fn store(session: Session, Valid(input): Valid<StartRecovery>) -> laravel::Result<Redirect> {
    let locale = session.get::<Locale>("locale").unwrap_or_default();
    let mut started: Option<Recovery> = None;
    for user in User::signing_in(&input.email).await? {
        let id = user.vereniging_id;
        let vereniging = id.scope(async || Vereniging::find_or_fail(id).await).await?;
        let recovery = Recovery::start(&vereniging, &input.email, &input.code, locale).await?;
        if recovery.matched() {
            started = Some(recovery);
            break;
        }
        started.get_or_insert(recovery);
    }
    let Some(recovery) = started else {
        invalid!(email => "noAccount");
    };
    session.put(RECOVERY, recovery);

    Ok(redirect!(account_recovery_code::show))
}
