// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The btw settings.

use laravel::prelude::*;

use crate::http::handlers::{btw_numbers, btw_statuses, fiscal_status};

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/settings/btw", fiscal_status::show);
    route.put("/settings/btw", fiscal_status::update);
    route.post("/settings/btw/status", btw_statuses::store);
    route.put("/settings/btw/nummers", btw_numbers::update);
}
