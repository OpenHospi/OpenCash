// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::csp_reports;

pub fn routes(route: &mut Router) {
    // The deploy workflow requires this exact body from the public URL, so it holds the version and nothing else.
    route.get("/version", async || {
        Json(json!({ "version": env!("CARGO_PKG_VERSION") }))
    });
    // A page with a fault reports on every load, so each client gets its own small allowance.
    route
        .post("/csp-report", csp_reports::store)
        .middleware(Throttle::per_minute(30).bucket("csp-report"));
}
