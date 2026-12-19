// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Dismissing a role a Congressus group proposed.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::http::handlers::congressus_roles;
use crate::models::{CongressusRoleProposal, User};

/// Dismisses the proposal; the next sync does not make it again.
pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Params(proposal): Params<i64>,
) -> laravel::Result<Redirect> {
    CongressusRoleProposal::dismiss(&actor, proposal).await?;

    Ok(redirect!(congressus_roles::index))
}
