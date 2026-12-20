// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The switch of a signed-in user to the account of the same address in another vereniging.

use laravel::auth::{Auth, Authenticated};
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::http::handlers::{home, issuer_sign_in, sign_in_verenigingen, vereniging_switch_passkeys};
use crate::http::middleware::SignedIn;
use crate::models::{SignInAccount, User, UserId, VerenigingId};

/// The session key of the account a switch waits to sign in to with its passkey.
pub(crate) const TARGET: &str = "vereniging_switch";

/// The account a switch waits to sign in to with its passkey.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Target {
    pub(crate) vereniging: VerenigingId,
    pub(crate) user: UserId,
}

/// The vereniging to switch to.
#[laravel::input]
#[validate(authenticated)]
pub struct Switch {
    #[validate(required.message("required"))]
    vereniging: VerenigingId,
}

/// Switches to the user's account in another vereniging: at once when this session signed in there
/// before, otherwise after that account's own sign-in, at its issuer or with its passkey.
// NOTE: ASVS 5.0 6.8.1 and 8.4.1 (owner, 2026-12-19; #812): each vereniging keeps its own sign-in
// rules and the session stays in one vereniging; the shared address never signs another account in.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    auth: Auth<User>,
    session: Session,
    inertia: Inertia,
    Valid(switch): Valid<Switch>,
) -> laravel::Result<Response> {
    let target = switch.vereniging;
    if target == user.vereniging_id {
        return Ok(redirect!(home::show).into_response());
    }
    let accounts = match &user.sign_in_index {
        Some(address) => SignInAccount::of(address).await?,
        None => Vec::new(),
    };
    let Some(account) = accounts.into_iter().find(|account| account.vereniging_id == target) else {
        invalid!(vereniging => "unknownVereniging");
    };
    let other = target.scope(async || User::find_or_fail(account.user_id).await).await?;
    SignedIn::keep(&session, user.id);

    // NOTE: decision on #995 (owner, 2026-12-19): a member whose access ended resumes nothing; the
    // account's own sign-in then refuses them.
    if SignedIn::resume(&session, target, other.id) && target.scope(async || other.admitted().await).await? {
        auth.login(&other).await?;
        return Ok(redirect!(home::show)
            .with_cookie(sign_in_verenigingen::remember(target))
            .into_response());
    }
    if other.issuer_subject_index.is_some()
        && let Some(leave) = issuer_sign_in::switch(target, &session, &inertia).await?
    {
        return Ok(leave.into_response());
    }
    session.put(
        TARGET,
        Target {
            vereniging: target,
            user: other.id,
        },
    );

    Ok(redirect!(vereniging_switch_passkeys::show).into_response())
}
