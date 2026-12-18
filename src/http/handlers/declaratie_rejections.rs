// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's rejection of a declaratie, with its reason.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Declaratie, DeclaratieError, DeclaratieId, Rejection, User};

/// Rejects the declaratie with the reason the penningmeester gave.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<DeclaratieId>,
    Valid(form): Valid<Rejection>,
) -> laravel::Result<Redirect> {
    match Declaratie::reject(&user, id, form).await {
        Ok(()) => Ok(Redirect::back()),
        Err(error) if matches!(error.downcast_ref::<DeclaratieError>(), Some(DeclaratieError::Decided)) => {
            invalid!(reason => "declaratieDecided")
        }
        Err(error) => Err(error),
    }
}
