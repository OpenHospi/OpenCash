// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The booking of a bank line from Te verwerken.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::te_verwerken;
use crate::models::{BankError, BankLine, BankLineId, Processing, User};

/// Books the line as the penningmeester confirmed or changed the proposal.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(line): Params<BankLineId>,
    Valid(form): Valid<Processing>,
) -> laravel::Result<Redirect> {
    match BankLine::process(&user, "POST /te-verwerken/{line}/boeking", line, form).await {
        Ok(_) => Ok(redirect!(te_verwerken::index)),
        Err(error) if matches!(error.downcast_ref::<BankError>(), Some(BankError::Processed)) => {
            invalid!(account => "bankLineProcessed")
        }
        Err(error) => Err(error),
    }
}
