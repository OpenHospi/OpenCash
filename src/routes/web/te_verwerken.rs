// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The lines that wait to be booked: bank, Mollie and Congressus.

use laravel::prelude::*;

use crate::http::handlers::{
    bank_line_bookings, bank_line_changes, bank_line_duplicates, bank_statements, congressus_collections,
    congressus_invoice_bookings, congressus_invoice_skips, congressus_invoice_write_offs, foreign_line_bookings,
    mollie_days, mollie_invoices, mollie_movements, mollie_settlements, te_verwerken,
};

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/te-verwerken", te_verwerken::index);
    route.post("/te-verwerken", bank_statements::store);
    route.post("/te-verwerken/{line}/boeking", bank_line_bookings::store);
    route.post("/te-verwerken/{line}/dubbel", bank_line_duplicates::store);
    route.post("/te-verwerken/valuta/{line}/boeking", foreign_line_bookings::store);
    route.post("/te-verwerken/{line}/bankwijziging", bank_line_changes::store);
    route.post("/te-verwerken/mollie/{day}", mollie_days::store);
    route.post(
        "/te-verwerken/mollie-uitbetalingen/{settlement}",
        mollie_settlements::store,
    );
    route.post("/te-verwerken/{line}/incasso", congressus_collections::store);
    route.post("/te-verwerken/mollie-facturen/{invoice}", mollie_invoices::store);
    route.post("/te-verwerken/mollie-bewegingen/{movement}", mollie_movements::store);
    route.post("/te-verwerken/congressus/overslaan", congressus_invoice_skips::store);
    route.post(
        "/te-verwerken/congressus/{invoice}/boeking",
        congressus_invoice_bookings::store,
    );
    route.post(
        "/te-verwerken/congressus/{invoice}/afboeking",
        congressus_invoice_write_offs::store,
    );
}
