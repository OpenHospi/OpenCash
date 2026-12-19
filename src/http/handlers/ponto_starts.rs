// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The first day OpenCash reads a bank account through Ponto ("Ingelezen vanaf").

use laravel::auth::Authenticated;
use laravel::http::RequestId;
use laravel::prelude::*;

use crate::http::handlers::integrations;
use crate::integrations::Integration;
use crate::models::{PontoAccount, PontoStart, User};

/// Moves the first day of the account.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(account): Params<i64>,
    request_id: RequestId,
    Valid(form): Valid<PontoStart>,
) -> laravel::Result<Redirect> {
    PontoAccount::change_start(&user, account, form, &request_id.to_string()).await?;

    Ok(redirect!(integrations::show, Integration::Ponto.slug()))
}
