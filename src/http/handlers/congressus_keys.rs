// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Saving and removing the vereniging's Congressus API key.

use laravel::auth::Authenticated;
use laravel::http::RequestId;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::congressus::CongressusError;
use crate::http::handlers::integrations;
use crate::integrations::Integration;
use crate::models::{CongressusKey, IntegrationPolicy, User};

/// The API key the penningmeester copied from Congressus Manager.
#[laravel::input]
#[validate(authorize(IntegrationPolicy::connect))]
pub struct Key {
    // No specification governs this: our own design; a key is one token without spaces.
    #[validate(required.message("required"), regex(r"\A\S{1,512}\z").message("congressusKey"))]
    key: String,
}

/// Checks the key against Congressus and stores it encrypted; it is never shown again.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    request_id: RequestId,
    Valid(input): Valid<Key>,
) -> laravel::Result<Redirect> {
    match CongressusKey::save(&user, input.key, &request_id.to_string()).await {
        Ok(_) => Ok(redirect!(integrations::show, Integration::Congressus.slug())),
        Err(error) => match error.downcast_ref::<CongressusError>() {
            Some(CongressusError::Expired) => invalid!(key => "congressusExpired"),
            Some(CongressusError::Refused(_)) => invalid!(key => "congressusRefused"),
            Some(
                CongressusError::Unreachable(_)
                | CongressusError::Failed(_)
                | CongressusError::RateLimited(_)
                | CongressusError::Unreadable
                | CongressusError::Gate(_),
            ) => {
                invalid!(key => "congressusUnreachable")
            }
            None => Err(error),
        },
    }
}

/// Removes the key; OpenCash reads nothing from Congressus after.
pub async fn destroy(Authenticated(user): Authenticated<User>, request_id: RequestId) -> laravel::Result<Redirect> {
    CongressusKey::remove(&user, &request_id.to_string()).await?;

    Ok(redirect!(integrations::show, Integration::Congressus.slug()))
}
