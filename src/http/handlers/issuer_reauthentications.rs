// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::prelude::*;

use serde::{Deserialize, Serialize};

use crate::http::handlers::{account_handovers, issuer_sign_in};
use crate::models::User;

/// The session key of the page the issuer's return goes back to.
pub(crate) const BACK: &str = "reauthentication_back";

/// The page that asked the re-authentication, when it is not Passkeys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum Back {
    /// A new e-mail address.
    Profiel,
    /// Ending the other sessions.
    Sessies,
    /// Letting an MCP client act for the user.
    Toestemming,
}

/// What the re-authentication is for: a first passkey, the handover of the account, or the change
/// on the page `back` names.
#[laravel::input]
#[validate(authenticated)]
pub struct Purpose {
    handover: Option<bool>,
    back: Option<Back>,
}

/// Sends a user who signs in through the vereniging's issuer there to sign in again, so they may add
/// a first passkey, hand the account over, give a new e-mail address, end the other sessions or let
/// an MCP client act for them; a user without an issuer identity gets a `404`.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    inertia: Inertia,
    Valid(purpose): Valid<Purpose>,
) -> laravel::Result<HttpResponse> {
    if purpose.handover == Some(true) {
        session.put(account_handovers::ASKED, true);
    } else {
        session.forget(account_handovers::ASKED);
    }
    match purpose.back {
        Some(back) => session.put(BACK, back),
        None => session.forget(BACK),
    }
    let mcp = purpose.back == Some(Back::Toestemming);
    let first_passkey = purpose.back.is_none() && purpose.handover != Some(true);
    issuer_sign_in::reauthenticate(&user, false, mcp, first_passkey, &session, &inertia)
        .await?
        .or_abort(404)
}
