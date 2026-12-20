// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The vereniging's own life in OpenCash: its overview, its review, its start and its leaving.

use laravel::http::middleware::{LimitUploads, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{
    home, kvk_extracts, kvk_number_lookups, kvk_number_requests, leaving, review_answers, skipped_start_items,
    takeover_objections, vereniging_details, vereniging_logos,
};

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
    route.get("/settings/vereniging", vereniging_details::index);
    route.put("/settings/vereniging", vereniging_details::update);
    // Each lookup asks free.bedrijfsdata.nl, so a bestuurslid looks up five numbers a minute.
    // NOTE: OWASP ASVS 5.0 2.4.1: an outbound call per request is bounded in rate.
    route
        .post("/settings/vereniging/kvk-nummer", kvk_number_lookups::store)
        .middleware(Throttle::per_minute(5).bucket("kvk-number"));
    route.delete("/settings/vereniging/kvk-nummer", kvk_number_lookups::destroy);
    route.post("/settings/vereniging/kvk-nummer/aanvraag", kvk_number_requests::store);
    route.get("/settings/logo", vereniging_logos::index);
    // One logo of at most 2 MB, with room for the form around it, three a minute per user.
    // NOTE: OWASP ASVS 5.0 5.2.1: each upload is decoded, so their size and rate are bounded.
    route
        .post("/settings/logo", vereniging_logos::store)
        .middleware(LimitUploads::megabytes(3))
        .middleware(Throttle::per_minute(3).bucket("logo"));
    route.get("/settings/logo/{logo}", vereniging_logos::show);
    route.put("/settings/vertrek", leaving::update);
    route.delete("/settings/vertrek", leaving::destroy);
}
