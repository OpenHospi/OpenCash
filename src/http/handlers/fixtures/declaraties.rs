// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

//! The work queues: bank lines to process and declaraties to submit and review.

use laravel::inertia::{Page, props};
use serde_json::json;

use laravel::prelude::*;

use super::{COMMISSIES, Variant, render, shell};

/// Shows the bank lines that wait for a booking, with the bank balance against the ledger.
pub async fn te_verwerken(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    render(
        "Fixtures/TeVerwerken",
        props! {
            shell => shell(&variant),
            accounts => json!([
                { "name": "Bank", "iban": "NL91 ABNA 0417 1643 00", "statement": "2026-09-30", "bank": 1234567, "ledger": 1209567, "difference": 25000 },
                { "name": "Bank Almanakcommissie", "iban": "NL20 INGB 0001 2345 67", "statement": "2026-09-30", "bank": 98000, "ledger": 98000, "difference": 0 },
            ]),
            lines => json!([
                { "id": 1, "date": "2026-09-29", "counterparty": "Drukkerij Voorbeeld", "description": "Factuur 2026-118", "cents": -24500, "proposal": { "account": "4300 Drukwerk", "commissie": "Almanakcommissie" } },
                { "id": 2, "date": "2026-09-29", "counterparty": "J. de Vries", "description": "Contributie 2026-2027", "cents": 2500, "proposal": { "account": "8000 Contributie", "commissie": "Algemeen" } },
                { "id": 3, "date": "2026-09-30", "counterparty": "Voorbeeld Catering", "description": "Borrel 26-09", "cents": -18750, "proposal": null },
                { "id": 4, "date": "2026-09-30", "counterparty": "A. Jansen", "description": "Declaratie 14", "cents": -3120, "proposal": { "account": "1600 Te betalen declaraties", "commissie": null } },
            ]),
        },
    )
}

/// Lists the signed-in member's own declaraties, with the form to submit one.
pub async fn index(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    render(
        "Fixtures/Declaraties",
        props! {
            shell => shell(&variant),
            commissies => COMMISSIES,
            declaraties => json!([
                { "id": 14, "date": "2026-09-26", "description": "Boodschappen borrel", "commissie": "Activiteitencommissie", "cents": 3120, "status": "uitbetaald" },
                { "id": 17, "date": "2026-09-29", "description": "Treinkaartje sponsorgesprek", "commissie": "Algemeen", "cents": 1840, "status": "goedgekeurd" },
                { "id": 19, "date": "2026-10-01", "description": "Plakband en stiften", "commissie": "Almanakcommissie", "cents": 1299, "status": "ingediend" },
                { "id": 12, "date": "2026-09-12", "description": "Taxi na feest", "commissie": "Activiteitencommissie", "cents": 4500, "status": "afgewezen", "reason": "Geen bon bijgevoegd." },
            ]),
        },
    )
}

/// Shows the queue of submitted declaraties with the receipt of the selected one.
pub async fn beoordelen(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    render(
        "Fixtures/Beoordelen",
        props! {
            shell => shell(&variant),
            queue => json!([
                { "id": 19, "date": "2026-10-01", "person": "A. Jansen", "description": "Plakband en stiften", "commissie": "Almanakcommissie", "cents": 1299, "iban": "NL02 ABNA 0123 4567 89" },
                { "id": 20, "date": "2026-10-02", "person": "B. de Boer", "description": "Prijzen pubquiz", "commissie": "Activiteitencommissie", "cents": 2750, "iban": "NL44 RABO 0123 4567 89" },
                { "id": 21, "date": "2026-10-02", "person": "C. Visser", "description": "Parkeren studiereis", "commissie": "Studiereiscommissie", "cents": 1500, "iban": "NL86 INGB 0002 4455 88" },
            ]),
        },
    )
}
