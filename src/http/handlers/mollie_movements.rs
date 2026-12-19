// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A Mollie movement OpenCash does not book, marked handled in Te verwerken (docs/ARCHITECTURE.md
//! 5.1).

use laravel::auth::Authenticated;
use laravel::http::RequestId;
use laravel::prelude::*;

use crate::models::{MollieTransaction, MollieTransactionId, User};

/// Marks a movement the penningmeester booked by hand as handled.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<MollieTransactionId>,
    request_id: RequestId,
) -> laravel::Result<Redirect> {
    MollieTransaction::handle(&user, &request_id.to_string(), id).await?;

    Ok(Redirect::back())
}
