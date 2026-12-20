// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::http::{Method, Next, middleware};
use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::config::site::Publisher;
use crate::models::Signup;

/// Lets a request through to the signup while the team has signups open. While they are closed, a
/// page of the signup says "Binnenkort" and every other request is refused with a `403`.
// NOTE: owner, 2026-12-20 (#1159): signups stay closed until go-live, and the team opens them on
// the admin dashboard.
#[middleware]
pub async fn signups_open(request: Request, next: Next) -> laravel::Result<Response> {
    if Signup::are_open().await? {
        return Ok(next.run(request).await);
    }
    laravel::abort_if(request.method() != Method::GET, 403)?;
    let config = laravel::config();
    let publisher = config.section::<Publisher>();

    Ok(inertia::render(
        "Site/SignupSoon",
        props! { publisher => publisher.identity(), signupsOpen => false },
    )
    .into_response())
}
