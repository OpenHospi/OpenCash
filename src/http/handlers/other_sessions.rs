// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authenticated;
use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::http::middleware::SignedIn;
use crate::models::User;

/// Ends every other session of the user and keeps this one signed in, under a new session id.
// NOTE: ASVS 5.0 7.4.3: after a change to an authentication factor the user may end the other
// sessions; `scope_to_vereniging` refuses a session signed in before this moment.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    session: Session,
    inertia: Inertia,
) -> laravel::Result<Redirect> {
    User::end_sessions(&user, user.id).await?;
    session.regenerate()?;
    SignedIn::start(&session, user.vereniging_id);
    inertia.flash("endedOthers", true);

    Ok(Redirect::back())
}
