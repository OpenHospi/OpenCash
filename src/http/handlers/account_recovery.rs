// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The recovery of an account that lost every passkey, at the vereniging's own sign-in link: the
//! e-mail address and a recovery code first.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::handlers::account_recovery_code;
use crate::http::handlers::language::Locale;
use crate::models::{Recovery, Vereniging};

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
pub async fn show(Params(slug): Params<String>) -> laravel::Result<Page> {
    let vereniging = Vereniging::by_slug(&slug).await?;

    Ok(inertia::render(
        "Auth/Recover",
        props! { vereniging => vereniging.name, slug => vereniging.slug },
    ))
}

/// Starts the recovery and goes on to the e-mailed code, whether or not the address and the code
/// matched (ASVS 5.0 6.3.8).
pub async fn store(
    Params(slug): Params<String>,
    session: Session,
    Valid(input): Valid<StartRecovery>,
) -> laravel::Result<Redirect> {
    let vereniging = Vereniging::by_slug(&slug).await?;
    let recovery = Recovery::start(
        &vereniging,
        &input.email,
        &input.code,
        session.get::<Locale>("locale").unwrap_or_default(),
    )
    .await?;
    session.put(RECOVERY, recovery);

    Ok(redirect!(account_recovery_code::show, slug))
}
