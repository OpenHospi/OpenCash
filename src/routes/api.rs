// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::prelude::*;
use serde_json::json;

pub fn routes(route: &mut Router) {
    // The deploy workflow requires this exact body from the public URL, so it holds the version and nothing else.
    route.get("/version", async || {
        Json(json!({ "version": env!("CARGO_PKG_VERSION") }))
    });
}
