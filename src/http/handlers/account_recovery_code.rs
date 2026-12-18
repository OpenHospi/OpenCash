// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The code e-mailed for a recovery, which the session that asked for it checks.

use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::account_recovery::{self, RECOVERY};
use crate::http::handlers::account_recovery_passkey::{self, RECOVERED};
use crate::models::{Check, Recovery, Vereniging};

/// The code from the e-mail.
#[laravel::input]
#[validate(anyone)]
pub struct EmailedCode {
    #[validate(required.message("emailedCode"), max_length(16).message("emailedCode"))]
    code: String,
}

/// Shows the field for the e-mailed code, or the start of a recovery when none waits.
pub async fn show(session: Session) -> laravel::Result<Response> {
    let Some(id) = session.get::<Recovery>(RECOVERY).map(|recovery| recovery.vereniging) else {
        return Ok(redirect!(account_recovery::show).into_response());
    };
    let vereniging = id.scope(async || Vereniging::find_or_fail(id).await).await?;

    Ok(inertia::render("Auth/RecoveryCode", props! { vereniging => vereniging.name }).into_response())
}

/// Checks the e-mailed code: a match goes on to the new passkey, a wrong code takes another try
/// until the recovery is over.
pub async fn store(session: Session, Valid(input): Valid<EmailedCode>) -> laravel::Result<Redirect> {
    let Some(recovery) = session.pull::<Recovery>(RECOVERY) else {
        invalid!(code => "recoveryOver");
    };

    match recovery.check(&input.code) {
        Check::Passed(recovered) => {
            session.put(RECOVERED, recovered);
            Ok(redirect!(account_recovery_passkey::show))
        }
        Check::Wrong(recovery) => {
            session.put(RECOVERY, recovery);
            invalid!(code => "emailedCode");
        }
        Check::Over => invalid!(code => "recoveryOver"),
    }
}
