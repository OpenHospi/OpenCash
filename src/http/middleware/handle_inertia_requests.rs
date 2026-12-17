// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::http::handlers::language::Locale;
use crate::http::middleware::session_ends_in;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        Ok(props! {
            locale => Locale::of(request),
            sessionEndsIn => session_ends_in(request.session()?)?,
        })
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
