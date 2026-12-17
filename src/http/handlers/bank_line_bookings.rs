// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The booking of a bank line from Te verwerken.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{BankError, BankLine, BankLineId, DocumentError, Processing, User};

/// Books the line as the penningmeester confirmed or changed the proposal.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(line): Params<BankLineId>,
    Valid(form): Valid<Processing>,
) -> laravel::Result<Redirect> {
    match BankLine::process(&user, "POST /te-verwerken/{line}/boeking", line, form).await {
        Ok(_) => Ok(Redirect::back()),
        Err(error) if matches!(error.downcast_ref::<BankError>(), Some(BankError::Processed)) => {
            invalid!(account => "bankLineProcessed")
        }
        Err(error) if matches!(error.downcast_ref::<DocumentError>(), Some(DocumentError::Linked)) => {
            invalid!(document => "documentLinked")
        }
        Err(error) => Err(error),
    }
}
