// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Relaties.

use laravel::prelude::*;

use crate::http::handlers::relaties;

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/relaties", relaties::index);
    route.post("/relaties", relaties::store);
    route.get("/relaties/{relatie}", relaties::show);
    route.put("/relaties/{relatie}", relaties::update);
    route.delete("/relaties/{relatie}", relaties::destroy);
}
