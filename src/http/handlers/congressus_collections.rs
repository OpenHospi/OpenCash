// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A bank line booked as the direct debit or storno of the Congressus invoices it matches.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{BankError, BankLineId, CongressusCollection, User};

/// Books the line against the receivable of the invoices it matches.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(line): Params<BankLineId>,
) -> laravel::Result<Redirect> {
    match CongressusCollection::collect(&user, "POST /te-verwerken/{line}/incasso", line).await {
        Ok(_) => Ok(Redirect::back()),
        Err(error) if matches!(error.downcast_ref::<BankError>(), Some(BankError::Processed)) => {
            invalid!(line => "bankLineProcessed")
        }
        Err(error) => Err(error),
    }
}
