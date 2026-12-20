// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Journal entries, concepts, recurring bookings, corrections and the kas.

use laravel::prelude::*;

use crate::http::handlers::{
    concepts, corrections, entry_documents, journal_entries, kasopnames, recurring_bookings, recurring_skips,
    redactions,
};

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/boekingen", journal_entries::index);
    route.get("/boekingen/nieuw", journal_entries::create);
    route.post("/boekingen", journal_entries::store);
    route.get("/boekingen/concepten", concepts::index);
    route.post("/boekingen/concepten", concepts::store);
    route.put("/boekingen/concepten/{concept}", concepts::update);
    route.delete("/boekingen/concepten/{concept}", concepts::destroy);
    route.get("/boekingen/terugkerend", recurring_bookings::index);
    route.post("/boekingen/terugkerend", recurring_bookings::store);
    route.delete("/boekingen/terugkerend/{recurring}", recurring_bookings::destroy);
    route.post("/boekingen/terugkerend/{recurring}/overslaan", recurring_skips::store);
    route.get("/boekingen/kas", kasopnames::index);
    route.post("/boekingen/kas", kasopnames::store);
    route.get("/boekingen/{entry}", journal_entries::show);
    route.get("/boekingen/{entry}/correctie", corrections::create);
    route.post("/boekingen/{entry}/documenten", entry_documents::store);
    route.post("/boekingen/{entry}/correctie", corrections::store);
    route.post("/boekingen/{entry}/verwijderingen", redactions::store);
}
