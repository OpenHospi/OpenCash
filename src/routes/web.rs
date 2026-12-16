// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only AND MIT

use laravel::prelude::*;

use crate::http::handlers::{fixtures, language, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route.put("/language", language::update);
    route.get("/_fixtures/components", fixtures::show);

    route.fallback(async || laravel::abort(404));
}
