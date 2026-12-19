// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The calls of Mollie's webhooks, which only start a vereniging's pull sooner
//! (`docs/ARCHITECTURE.md` 5.1).

use laravel::prelude::*;

use crate::models::MollieConnection;

/// Checks the signature of a call for the connection `connection` and queues its pull.
pub async fn store(Params(connection): Params<i64>, request: Request) -> laravel::Result<StatusCode> {
    let body = request.content().or_abort(400)?;
    let signatures = request
        .headers()
        .get_all("x-mollie-signature")
        .iter()
        .filter_map(|value| value.to_str().ok());
    MollieConnection::heard(connection, body, signatures).await?;

    Ok(StatusCode::OK)
}
