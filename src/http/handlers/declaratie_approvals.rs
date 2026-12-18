// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's approval of a declaratie, which books it.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Approval, Declaratie, DeclaratieError, DeclaratieId, User};

/// Approves and books the declaratie as the penningmeester set it.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<DeclaratieId>,
    Valid(form): Valid<Approval>,
) -> laravel::Result<Redirect> {
    match Declaratie::approve(&user, "POST /declaraties/{declaratie}/goedkeuring", id, form).await {
        Ok(_) => Ok(Redirect::back()),
        Err(error) if matches!(error.downcast_ref::<DeclaratieError>(), Some(DeclaratieError::Decided)) => {
            invalid!(account => "declaratieDecided")
        }
        Err(error) => Err(error),
    }
}
