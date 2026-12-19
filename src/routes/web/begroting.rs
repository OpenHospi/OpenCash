// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The begroting and its warnings.

use laravel::prelude::*;

use crate::http::handlers::{begrotingen, budget_warning, buffer_floor};

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/settings/begroting", begrotingen::index);
    route.put("/settings/begroting/drempel", budget_warning::update);
    route.put("/settings/begroting/buffer", buffer_floor::update);
    route.post("/begrotingen", begrotingen::store);
    route.put("/begrotingen/{begroting}", begrotingen::update);
    route.put("/begrotingen/{begroting}/vaststelling", begrotingen::adopt);
}
