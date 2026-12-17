// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Whether the browser's session is still signed in, which an open page asks when it comes back
//! into view or when its sign-in should have ended.

use laravel::auth::Auth;
use laravel::prelude::*;

use crate::http::middleware::session_holds;
use crate::models::User;

/// Answers `204` while the session is signed in and `401` once it ended, with no body.
// NOTE: the route skips `scope_to_vereniging`, so asking is no activity and never renews the idle
// timeout (ASVS 5.0 7.3.1). It needs no throttle: a guest's answer touches no database, and a
// signed-in one costs one lookup of the user, less than any page.
pub async fn show(auth: Auth<User>, session: Session) -> laravel::Result<StatusCode> {
    Ok(if session_holds(&auth, &session).await? {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::UNAUTHORIZED
    })
}
