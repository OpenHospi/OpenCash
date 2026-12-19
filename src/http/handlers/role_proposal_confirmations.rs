// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Confirming a role a Congressus group proposed.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;

use crate::congressus::CongressusError;
use crate::http::handlers::{congressus_invitations, congressus_roles};
use crate::models::{CongressusRoleProposal, InvitationError, ProposalError, RoleError, User};

/// The ALV date of a kascommissie role, when it is not the membership's start.
#[laravel::input]
#[validate(authenticated)]
pub struct Confirmation {
    appointed_on: Option<Date>,
}

/// Confirms the proposal, which grants the role or sends the invitation that grants it.
pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Params(proposal): Params<i64>,
    Valid(input): Valid<Confirmation>,
) -> laravel::Result<Redirect> {
    match CongressusRoleProposal::confirm(&actor, proposal, input.appointed_on).await {
        Ok(()) => Ok(redirect!(congressus_roles::index)),
        Err(error) => {
            if let Some(refusal) = error.downcast_ref::<ProposalError>() {
                match refusal {
                    ProposalError::NoEmail => invalid!(proposal => "noEmail"),
                    ProposalError::NoAppointment => invalid!(appointed_on => "appointedOn"),
                    ProposalError::Own => {}
                }
            }
            if matches!(error.downcast_ref(), Some(InvitationError::Bestuurslid)) {
                invalid!(proposal => "bestuurslid");
            }
            if error.downcast_ref::<RoleError>().is_some() {
                invalid!(proposal => "lastPenningmeester");
            }
            if let Some(refusal) = error.downcast_ref::<CongressusError>() {
                invalid!(proposal => congressus_invitations::reason(refusal));
            }
            Err(error)
        }
    }
}
