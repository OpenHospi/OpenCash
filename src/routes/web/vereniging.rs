// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The vereniging's own life in OpenCash: its overview, its review, its start and its leaving.

use laravel::http::middleware::{LimitUploads, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{home, kvk_extracts, leaving, review_answers, skipped_start_items, takeover_objections};

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/home", home::show);
    // One extract of at most 5 MB, with room for the form around it, three a minute per user.
    // NOTE: OWASP ASVS 5.0 2.4.1: each check reads a PDF and may fetch CRLs.
    route
        .post("/kvk-uittreksel", kvk_extracts::store)
        .middleware(LimitUploads::megabytes(6))
        .middleware(Throttle::per_minute(3).bucket("kvk-extract"));
    route.post("/overname/bezwaar", takeover_objections::store);
    route.post("/aanmelding/vragen/{question}/antwoord", review_answers::store);
    route.post("/aan-de-slag/overgeslagen", skipped_start_items::store);
    route.delete("/aan-de-slag/overgeslagen", skipped_start_items::destroy);
    route.put("/settings/vertrek", leaving::update);
    route.delete("/settings/vertrek", leaving::destroy);
}
