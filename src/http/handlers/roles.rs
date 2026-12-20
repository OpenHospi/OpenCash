// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The role of one user, which only the penningmeester changes or revokes.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::rate_limit::TooManyAttempts;
use laravel::time::civil::Date;
use laravel::validation::invalid;

use crate::http::handlers::users;
use crate::models::{Grant, Invitation, InvitationError, Role, RoleError, RoleKind, RolePolicy, User, UserId};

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

/// Changes the role of a user into another one, or offers a member without a role one: the member
/// gets one invitation mail to make a passkey, and the role is theirs once a passkey accepts it.
// NOTE: decision on #995 (owner, 2026-12-19): a role is given apart from the member list; ASVS 5.0
// 6.3.3: a full-ledger role signs in with a passkey, never with the issuer's password alone.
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
    let held = Role::current()
        .filter(Role::vereniging_id.eq(actor.vereniging_id) & Role::user_id.eq(user))
        .exists()
        .await?;
    if held {
        return match Role::change(&actor, user, grant).await {
            Ok(_) => Ok(redirect!(users::index)),
            Err(error) => refused(error),
        };
    }
    let member = User::query()
        .filter(User::vereniging_id.eq(actor.vereniging_id) & User::id.eq(user))
        .first_or_fail()
        .await?;
    match Invitation::send(&actor, &member.person().await?, Some(grant)).await {
        Ok(()) => Ok(redirect!(users::index)),
        Err(error) => match error.downcast_ref::<InvitationError>() {
            Some(InvitationError::Bestuurslid) => invalid!(kind => "bestuurslid"),
            Some(InvitationError::Taken) => invalid!(kind => "emailTaken"),
            _ if error.downcast_ref::<TooManyAttempts>().is_some() => invalid!(kind => "tooManyInvitations"),
            _ => Err(error),
        },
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
