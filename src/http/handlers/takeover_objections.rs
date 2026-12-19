// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The objection of a role holder to a takeover request, which stops it.

use laravel::auth::Authenticated;
use laravel::http::RequestId;
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::home;
use crate::models::{TakeoverError, TakeoverRequest, User};

/// Stops the open takeover request of the user's vereniging.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    request_id: RequestId,
    inertia: Inertia,
) -> laravel::Result<Redirect> {
    match TakeoverRequest::object(&user, &request_id.to_string()).await {
        Ok(()) => {
            inertia.flash("takeover", "objected");
            Ok(redirect!(home::show))
        }
        Err(error) if matches!(error.downcast_ref(), Some(TakeoverError::Late)) => invalid!(takeover => "takeoverLate"),
        Err(error) => Err(error),
    }
}
