// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::time::SignedDuration;

use crate::config::admin::AdminDashboard;
use crate::config::database::ADMIN_CONNECTION;
use crate::encryption;
use crate::http::handlers::admin::sign_in;
use crate::models::Admin;

/// How long an admin session may sit idle.
// NOTE: ASVS 5.0 7.3.1; OWASP Session Management Cheat Sheet, "Session Expiration": shorter than the
// 30 minutes of a vereniging's session, for the platform's own console (docs/ARCHITECTURE.md 4.4).
const IDLE: SignedDuration = SignedDuration::from_mins(15);

/// How long an admin session lasts at most, which bounds how long a removal from a Workspace group
/// takes to end access.
// NOTE: ASVS 5.0 7.3.2; docs/ARCHITECTURE.md 4.4.
const ABSOLUTE: SignedDuration = SignedDuration::from_hours(2);

const ADMIN: &str = "admin";

impl Admin {
    /// Records in the session that `self` signed in now, under a new session id.
    ///
    /// # Errors
    ///
    /// Fails when the operating system can't provide random bytes for the new id.
    pub fn start(self, session: &Session) -> laravel::Result<()> {
        // NOTE: ASVS 5.0 7.2.4: a new session token at every sign-in.
        session.regenerate()?;
        session.put(ADMIN, self);
        Ok(())
    }

    /// Returns the admin the session holds; the `admin` middleware lets no request without one
    /// reach a handler.
    ///
    /// # Errors
    ///
    /// Returns a `401` when the session holds no admin.
    pub fn of(session: &Session) -> laravel::Result<Self> {
        session.get(ADMIN).or_abort(401)
    }
}

/// Answers `404` on the dashboard's own host to every route not bound to that host, so it serves
/// the dashboard's routes and nothing else. On the app's host the dashboard's routes do not match.
#[middleware]
pub async fn keep_admin_apart(request: Request, next: Next) -> laravel::Result<Response> {
    let config = laravel::config();
    let admin_host = config
        .section::<AdminDashboard>()
        .host()
        .filter(|host| request.host().eq_ignore_ascii_case(host));
    if let Some(host) = admin_host {
        let admin_route = request
            .current_route()
            .and_then(|route| route.domain())
            .is_some_and(|domain| domain.eq_ignore_ascii_case(host));
        if !admin_route {
            return Err(laravel::abort(404));
        }
    }

    Ok(next.run(request).await)
}

/// Runs an admin request on the admin user's own connection, which reads the metadata view and
/// writes the admin audit log and nothing else, and with the admin's own OpenBao token.
#[middleware]
pub async fn on_admin_connection(request: Request, next: Next) -> laravel::Result<Response> {
    Ok(db::using_connection(ADMIN_CONNECTION, encryption::as_admin(next.run(request))).await)
}

/// Lets only a signed-in admin through, and ends an admin session that sat idle too long or lasted
/// too long.
#[middleware]
pub async fn admin(session: Session, request: Request, next: Next) -> laravel::Result<Response> {
    let Some(mut admin) = session.get::<Admin>(ADMIN) else {
        return Ok(redirect!(sign_in::show).into_response());
    };
    let now = laravel::now().timestamp();
    if now.duration_since(admin.seen) >= IDLE || now.duration_since(admin.at) >= ABSOLUTE {
        session.invalidate()?;
        return Ok(redirect!(sign_in::show).into_response());
    }
    admin.seen = now;
    session.put(ADMIN, admin);

    Ok(next.run(request).await)
}
