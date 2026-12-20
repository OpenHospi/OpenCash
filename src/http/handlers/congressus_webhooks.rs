// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The calls of the Congressus webhooks, which only start a vereniging's role watch and member sync
//! sooner (#56, #995).

use laravel::prelude::*;

use crate::models::CongressusWebhook;

/// Checks the signature of a call at the URL of `token` and queues the role watch and the member sync.
pub async fn store(Params(token): Params<String>, request: Request) -> laravel::Result<StatusCode> {
    let body = request.content().or_abort(400)?;
    let header = |name: &str| request.headers().get(name).and_then(|value| value.to_str().ok());
    CongressusWebhook::heard(
        &token,
        header("x-congressus-timestamp"),
        header("x-congressus-signature"),
        body,
    )
    .await?;

    Ok(StatusCode::OK)
}
