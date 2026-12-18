// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A new invitation for a user who has no passkey yet.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::rate_limit::TooManyAttempts;
use laravel::validation::invalid;

use crate::http::handlers::users;
use crate::models::{Invitation, InvitationError, User, UserId};

/// Sends the invitation again, which voids the earlier link.
pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Params(user): Params<UserId>,
) -> laravel::Result<Redirect> {
    match Invitation::resend(&actor, user).await {
        Ok(_) => Ok(redirect!(users::index)),
        Err(error) if matches!(error.downcast_ref(), Some(InvitationError::Accepted)) => invalid!(role => "accepted"),
        Err(error) if matches!(error.downcast_ref(), Some(InvitationError::Art9Ground)) => {
            invalid!(role => "art9Ground")
        }
        Err(error) if error.downcast_ref::<TooManyAttempts>().is_some() => invalid!(role => "tooManyInvitations"),
        Err(error) => Err(error),
    }
}
