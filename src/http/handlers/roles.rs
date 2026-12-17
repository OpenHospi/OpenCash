// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The role of one user, which only the penningmeester changes or revokes.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;

use crate::http::handlers::users;
use crate::models::{Grant, Role, RoleError, RoleKind, RolePolicy, User, UserId};

#[laravel::input]
#[validate(authorize(RolePolicy::change))]
pub struct ChangeRole {
    #[validate(one_of([RoleKind::Bestuur, RoleKind::Kascommissie, RoleKind::AspirantPenningmeester]).message("kind"))]
    kind: RoleKind,
    // NOTE: BW 2:48 lid 2: the ALV appoints the kascommissie, so its role records the date.
    #[validate(
        required_if(kind, "kascommissie").message("appointedOn"),
        prohibited_unless(kind, "kascommissie").message("appointedOn")
    )]
    appointed_on: Option<Date>,
}

/// Changes the role of a user into another one.
pub async fn update(
    Authenticated(actor): Authenticated<User>,
    Params(user): Params<UserId>,
    Valid(input): Valid<ChangeRole>,
) -> laravel::Result<Redirect> {
    let grant = match (input.kind, input.appointed_on) {
        (RoleKind::Kascommissie, Some(appointed_on)) => Grant::Kascommissie { appointed_on },
        (RoleKind::AspirantPenningmeester, _) => Grant::AspirantPenningmeester,
        _ => Grant::Bestuur,
    };
    match Role::change(&actor, user, grant).await {
        Ok(_) => Ok(redirect!(users::index)),
        Err(error) => refused(error),
    }
}

/// Revokes the role of a user, who stays a member without one.
pub async fn destroy(
    Authenticated(actor): Authenticated<User>,
    Params(user): Params<UserId>,
) -> laravel::Result<Redirect> {
    match Role::revoke(&actor, user).await {
        Ok(()) => Ok(redirect!(users::index)),
        Err(error) => refused(error),
    }
}

/// Shows the refusal to leave the vereniging without a penningmeester on the form.
fn refused(error: laravel::Error) -> laravel::Result<Redirect> {
    if error.downcast_ref::<RoleError>().is_some() {
        invalid!(role => "lastPenningmeester");
    }

    Err(error)
}
