// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's closing of an open boekjaar (docs/ARCHITECTURE.md 4.12).

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{BankError, Boekjaar, BoekjaarId, BoekjaarPolicy, User};

/// Why the penningmeester closes a boekjaar despite a Mollie difference or open year-end points;
/// asked only then.
#[laravel::input]
#[validate(authorize(BoekjaarPolicy::manage))]
pub struct BoekjaarClosing {
    #[validate(max_length(500).message("descriptionLength"))]
    reason: Option<String>,
}

/// Closes the boekjaar, after which the database takes no new entry dated in it.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<BoekjaarId>,
    Valid(form): Valid<BoekjaarClosing>,
) -> laravel::Result<Redirect> {
    match Boekjaar::close(&user, id, form.reason.as_deref()).await {
        Ok(()) => Ok(Redirect::back()),
        Err(error) if matches!(error.downcast_ref::<BankError>(), Some(BankError::LinesWaiting)) => {
            invalid!(boekjaar => "boekjaarLinesWaiting")
        }
        Err(error) => Err(error),
    }
}
