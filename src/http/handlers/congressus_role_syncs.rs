// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Reading the mapped Congressus groups again for new role proposals.

use laravel::auth::Authenticated;
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::congressus::CongressusError;
use crate::http::handlers::{congressus_invitations, congressus_roles};
use crate::models::{CongressusRoleProposal, User};

/// Proposes the roles of the memberships that run today and tells how many are new.
pub async fn store(Authenticated(actor): Authenticated<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    match CongressusRoleProposal::sync(&actor).await {
        Ok(proposed) => {
            inertia.flash("proposed", proposed);
        }
        Err(error) => match error.downcast_ref::<CongressusError>() {
            Some(refusal) => invalid!(sync => congressus_invitations::reason(refusal)),
            None => return Err(error),
        },
    }

    Ok(redirect!(congressus_roles::index))
}
