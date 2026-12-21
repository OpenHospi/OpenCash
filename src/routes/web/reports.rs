// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The reports.

use laravel::prelude::*;

use crate::http::handlers::{btw_aangiften, herziening_ratios, reports, reserves};

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/rapporten/alv-overzicht", reports::alv::show);
    route.get("/rapporten/grootboek", reports::grootboek::index);
    route.get("/rapporten/grootboek/{account}", reports::grootboek::show);
    route.get("/rapporten/saldibalans", reports::saldibalans::show);
    route.get("/rapporten/balans", reports::balans::show);
    route.get("/rapporten/btw", reports::btw::show);
    route.post("/rapporten/btw/aangiften", btw_aangiften::store);
    route.delete("/rapporten/btw/aangiften/{aangifte}", btw_aangiften::destroy);
    route.get("/rapporten/herziening", reports::herziening::show);
    route.put("/rapporten/herziening/verhouding", herziening_ratios::update);
    route.get(
        "/rapporten/staat-van-baten-en-lasten",
        reports::staat_van_baten_en_lasten::show,
    );
    route.get("/rapporten/openstaande-posten", reports::openstaande_posten::show);
    route.get("/rapporten/reserves", reports::reserves::index);
    route.put("/rapporten/reserves/{account}", reserves::update);
    route.post("/rapporten/reserves/{account}/overboeking", reserves::store);
    route.get("/rapporten/kostenplaatsen", reports::kostenplaatsen::index);
    route.get(
        "/rapporten/kostenplaatsen/{kostenplaats}",
        reports::kostenplaatsen::show,
    );
}
