// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The calls of Ponto's webhooks, which only start a vereniging's read sooner
//! (`docs/ARCHITECTURE.md` 5.2).

use laravel::prelude::*;

use crate::models::PontoConnection;

/// Checks the signature of a call and queues the read of its vereniging.
pub async fn store(request: Request) -> laravel::Result<StatusCode> {
    let body = request.content().or_abort(400)?;
    let signature = request
        .headers()
        .get("signature")
        .and_then(|value| value.to_str().ok())
        .or_abort(401)?;
    PontoConnection::heard(body, signature).await?;

    Ok(StatusCode::OK)
}
