// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The btw settings and the aangiften.

use laravel::prelude::*;

use crate::http::handlers::{btw_aangiften, btw_ids, btw_statuses, fiscal_status, omzetbelastingnummers};

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/settings/btw", fiscal_status::show);
    route.put("/settings/btw", fiscal_status::update);
    route.post("/settings/btw/status", btw_statuses::store);
    route.put("/settings/btw/btw-id", btw_ids::update);
    route.put("/settings/btw/omzetbelastingnummer", omzetbelastingnummers::update);
    route.post("/settings/btw/aangiften", btw_aangiften::store);
    route.delete("/settings/btw/aangiften/{aangifte}", btw_aangiften::destroy);
}
