// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The register of payments to people.

use laravel::prelude::*;

use crate::http::handlers::{betalingen_aan_personen, ontvanger_gegevens, ontvangers, vrijwilligersregeling_jaren};

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/betalingen-aan-personen", betalingen_aan_personen::index);
    route.post("/betalingen-aan-personen", betalingen_aan_personen::store);
    route.put("/betalingen-aan-personen/jaar", vrijwilligersregeling_jaren::update);
    route.delete("/betalingen-aan-personen/{betaling}", betalingen_aan_personen::destroy);
    route.get("/betalingen-aan-personen/personen/{ontvanger}", ontvangers::show);
    route.put("/betalingen-aan-personen/personen/{ontvanger}", ontvangers::update);
    route.put(
        "/betalingen-aan-personen/personen/{ontvanger}/gegevens",
        ontvanger_gegevens::update,
    );
}
