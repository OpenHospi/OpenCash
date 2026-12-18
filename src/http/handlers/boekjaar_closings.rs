// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's closing of an open boekjaar (docs/ARCHITECTURE.md 4.12).

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{BankError, Boekjaar, BoekjaarId, User};

/// Closes the boekjaar, after which the database takes no new entry dated in it.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<BoekjaarId>,
) -> laravel::Result<Redirect> {
    match Boekjaar::close(&user, id).await {
        Ok(()) => Ok(Redirect::back()),
        Err(error) if matches!(error.downcast_ref::<BankError>(), Some(BankError::LinesWaiting)) => {
            invalid!(boekjaar => "boekjaarLinesWaiting")
        }
        Err(error) => Err(error),
    }
}
