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

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
