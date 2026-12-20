// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The booking of a bank line in another currency from Te verwerken.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{BankError, ForeignLine, ForeignLineId, ForeignProcessing, User};

/// Books the line at the euro amount the penningmeester entered.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(line): Params<ForeignLineId>,
    Valid(form): Valid<ForeignProcessing>,
) -> laravel::Result<Redirect> {
    match ForeignLine::process(&user, "POST /te-verwerken/valuta/{line}/boeking", line, form).await {
        Ok(_) => Ok(Redirect::back()),
        Err(error) if matches!(error.downcast_ref::<BankError>(), Some(BankError::Processed)) => {
            invalid!(account => "bankLineProcessed")
        }
        Err(error) => Err(error),
    }
}
