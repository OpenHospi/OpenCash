// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Kostenplaatsen and subkostenplaatsen.

use laravel::prelude::*;

use crate::http::handlers::{
    kostenplaats_accounts, kostenplaatsen, kostenplaatsgroepen, subkostenplaatsen, subkostenplaatsen_layer,
};

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/settings/kostenplaatsen", kostenplaatsen::index);
    route.put("/settings/kostenplaatsgroepen", kostenplaatsgroepen::update);
    route.post("/kostenplaatsen", kostenplaatsen::store);
    route.patch("/kostenplaatsen/{kostenplaats}", kostenplaatsen::update);
    route.delete("/kostenplaatsen/{kostenplaats}", kostenplaatsen::destroy);
    route.put(
        "/kostenplaatsen/{kostenplaats}/rekeningen",
        kostenplaats_accounts::update,
    );
    route.put("/settings/subkostenplaatsen", subkostenplaatsen_layer::update);
    route.post("/subkostenplaatsen", subkostenplaatsen::store);
    route.patch("/subkostenplaatsen/{subkostenplaats}", subkostenplaatsen::update);
    route.delete("/subkostenplaatsen/{subkostenplaats}", subkostenplaatsen::destroy);
}
