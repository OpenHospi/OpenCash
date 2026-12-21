// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The begroting and its warnings.

use laravel::prelude::*;

use crate::http::handlers::{begrotingen, budget_warnings};

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/settings/begroting", begrotingen::index);
    route.put("/settings/begroting/waarschuwingen", budget_warnings::update);
    route.post("/begrotingen", begrotingen::store);
    route.put("/begrotingen/{begroting}", begrotingen::update);
    route.put("/begrotingen/{begroting}/vaststelling", begrotingen::adopt);
}
