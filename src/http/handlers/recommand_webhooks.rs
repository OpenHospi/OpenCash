// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The calls of a vereniging's Recommand webhook, which only start its fetch sooner
//! (`docs/ARCHITECTURE.md` 5.3).

use laravel::prelude::*;

use crate::models::RecommandConnection;

/// Checks the signature of a call for `connection` and queues the fetch of its vereniging.
pub async fn store(Params(connection): Params<i64>, request: Request) -> laravel::Result<StatusCode> {
    let body = request.content().or_abort(400)?;
    let signature = request
        .headers()
        .get("x-signature")
        .and_then(|value| value.to_str().ok())
        .or_abort(401)?;
    RecommandConnection::heard(connection, body, signature).await?;

    Ok(StatusCode::OK)
}
