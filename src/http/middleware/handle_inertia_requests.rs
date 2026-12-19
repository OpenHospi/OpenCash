// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::http::handlers::home;
use crate::http::handlers::language::Locale;
use crate::http::middleware::session_ends_in;
use crate::models::User;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    /// Shares the locale and the session's time left with every page, and the frame of the app with
    /// every page of a signed-in user, built when the page renders.
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let ends_in = session_ends_in(request.session()?)?;
        let mut shared = props! {
            locale => Locale::of(request),
            sessionEndsIn => ends_in,
        };
        // A session without a sign-in has no vereniging scope, so its user's frame cannot be read.
        if ends_in.is_some()
            && let Some(user) = request.user::<User>().await?
        {
            shared.insert("shell", inertia::lazy(async move || home::shell(&user).await));
        }

        Ok(shared)
    }

    // NOTE: ASVS 5.0 14.3.1: the back button shows no page of a session that ended, because every
    // sign-out clears the history key (laravel-rust 0.4 inertia.md, "History encryption").
    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
