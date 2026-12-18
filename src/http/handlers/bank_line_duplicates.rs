// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's decision on a possible duplicate in Te verwerken.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{BankError, BankLine, BankLineId, Duplicate, User};

/// Whether the line repeats the stored line or is a line of its own.
#[laravel::input]
#[validate(authenticated)]
pub struct Decision {
    #[validate(required.message("required"))]
    pub decision: Duplicate,
}

/// Records the decision; a confirmed duplicate leaves Te verwerken.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(line): Params<BankLineId>,
    Valid(form): Valid<Decision>,
) -> laravel::Result<Redirect> {
    match BankLine::decide(&user, "POST /te-verwerken/{line}/dubbel", line, form.decision).await {
        Ok(()) => Ok(Redirect::back()),
        Err(error) if matches!(error.downcast_ref::<BankError>(), Some(BankError::Decided)) => {
            invalid!(decision => "bankLineDecided")
        }
        Err(error) => Err(error),
    }
}
