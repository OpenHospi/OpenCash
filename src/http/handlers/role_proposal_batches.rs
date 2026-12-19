// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Confirming every open role proposal the person may decide in one action.

use laravel::auth::Authenticated;
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::congressus::CongressusError;
use crate::http::handlers::{congressus_invitations, congressus_roles};
use crate::models::{CongressusRoleProposal, User};

/// Confirms the proposals and tells how many were confirmed and how many stay open.
pub async fn store(Authenticated(actor): Authenticated<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    match CongressusRoleProposal::confirm_all(&actor).await {
        Ok((confirmed, open)) => {
            inertia.flash("confirmed", confirmed);
            inertia.flash("open", open);
        }
        Err(error) => match error.downcast_ref::<CongressusError>() {
            Some(refusal) => invalid!(proposal => congressus_invitations::reason(refusal)),
            None => return Err(error),
        },
    }

    Ok(redirect!(congressus_roles::index))
}
