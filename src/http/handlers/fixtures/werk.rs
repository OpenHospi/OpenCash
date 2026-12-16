// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

//! The work around the books: documents, the kas, fixed assets, payments to people, the
//! beginbalans and the year end.

use laravel::inertia::{Page, props};
use laravel::prelude::*;
use serde_json::json;

use super::{Variant, kostenplaatsen, render, shell};

/// Shows the inbox of documents without an entry, with a suggested bank line, and the archive of
/// every document (docs/ARCHITECTURE.md 4.10).
pub async fn documenten(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    render(
        "Fixtures/Documenten",
        props! {
            shell => shell(&variant),
            "canBook" => matches!(variant.role.as_str(), "" | "penningmeester"),
            boekjaren => ["2026-2027", "2025-2026"],
            inbox => json!([
                { "id": "d1", "name": "bon-supermarkt.jpg", "date": "2026-10-04", "cents": 3495, "counterparty": "Supermarkt Fictief",
                  "suggestion": { "date": "2026-10-05", "description": "Supermarkt Fictief 1234", "cents": -3495 } },
                { "id": "d2", "name": "factuur-zaalverhuur-2026-77.pdf", "date": "2026-09-29", "cents": 60000, "counterparty": "Zaalverhuur Voorbeeld",
                  "suggestion": null },
            ]),
            archive => json!([
                { "id": "d3", "name": "factuur-2026-118.pdf", "date": "2026-10-03", "cents": 25400, "counterparty": "Drukkerij Voorbeeld", "kostenplaats": "Almanakcommissie", "entry": "2026-0025" },
                { "id": "d4", "name": "afschrift-2026-10-02.xml", "date": "2026-10-02", "cents": null, "counterparty": "Bank", "kostenplaats": null, "entry": "2026-0023" },
                { "id": "d5", "name": "bon-busreis-gent.pdf", "date": "2026-09-28", "cents": 145000, "counterparty": "Touringcar Voorbeeld", "kostenplaats": "Reiscommissie", "entry": "2026-0020" },
            ]),
        },
    )
}

/// Shows the kas: its balance in the books, the last counts, and a new kasopname that books the
/// difference with a reason.
pub async fn kas(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    render(
        "Fixtures/Kas",
        props! {
            shell => shell(&variant),
            "canBook" => matches!(variant.role.as_str(), "" | "penningmeester"),
            accounts => json!([{ "number": "1000", "name": "Kas", "saldo": 23050 }, { "number": "1010", "name": "Kas Activiteitencommissie", "saldo": 4520 }]),
            counts => json!([
                { "date": "2026-09-22", "account": "Kas", "counted": 21050, "difference": 2000, "reason": "Fooi borrel niet geboekt", "entry": "2026-0017" },
                { "date": "2026-08-31", "account": "Kas", "counted": 18000, "difference": 0, "reason": null, "entry": null },
            ]),
        },
    )
}

/// Shows the register of fixed assets with their depreciation, as the server computes it.
pub async fn vaste_activa(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    render(
        "Fixtures/VasteActiva",
        props! {
            shell => shell(&variant),
            "canBook" => matches!(variant.role.as_str(), "" | "penningmeester"),
            threshold => 45000,
            kostenplaatsen => kostenplaatsen(),
            assets => json!([
                { "name": "Tap-installatie", "purchased": "2024-09-15", "cost": 180000, "years": 5, "depreciated": 72000, "bookValue": 108000, "account": "0100 Inventaris", "kostenplaats": "Algemeen" },
                { "name": "Beamer", "purchased": "2025-02-01", "cost": 65000, "years": 3, "depreciated": 34306, "bookValue": 30694, "account": "0100 Inventaris", "kostenplaats": "Activiteitencommissie" },
            ]),
        },
    )
}

/// Shows the register of payments to people and the year overview per person against the limits
/// of the vrijwilligersregeling (Wet LB 1964 art. 2 lid 6 en 7; docs/ARCHITECTURE.md 6.1).
pub async fn personen(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    render(
        "Fixtures/Personen",
        props! {
            shell => shell(&variant),
            "canBook" => matches!(variant.role.as_str(), "" | "penningmeester"),
            year => 2026,
            limits => json!({ "month": 22000, "year": 220000 }),
            payments => json!([
                { "recipient": "Noor Jansen", "date": "2026-10-01", "cents": 22000, "months": "sep 2026", "kind": "vrijwilligersvergoeding", "counted": true },
                { "recipient": "Lars de Boer", "date": "2026-09-30", "cents": 4500, "months": "sep 2026", "kind": "kostenvergoeding", "counted": false },
                { "recipient": "Robin de Voorzitter", "date": "2026-09-30", "cents": 30000, "months": "jul tot sep 2026", "kind": "vacatiegeld", "counted": true },
            ]),
            people => json!([
                { "name": "Noor Jansen", "adult": true, "total": 182000, "percent": 83, "status": "near" },
                { "name": "Robin de Voorzitter", "adult": true, "total": 90000, "percent": 41, "status": "within" },
                { "name": "Eva Visser", "adult": false, "total": 24000, "percent": 11, "status": "overMonth" },
            ]),
        },
    )
}

/// Shows the beginbalans of a boekjaar: one start balance per balance account, checked against the
/// eindsaldo of last year where that exists.
pub async fn beginbalans(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    let row = |number: &str, name: &str, kind: &str, cents: i64, previous: Option<i64>| json!({ "number": number, "name": name, "kind": kind, "cents": cents, "previous": previous, "matches": previous.is_none_or(|p| p == cents) });
    render(
        "Fixtures/Beginbalans",
        props! {
            shell => shell(&variant),
            boekjaar => "2026-2027",
            rows => json!([
                row("0100", "Inventaris", "bezitting", 150000, Some(150000)),
                row("1000", "Kas", "bezitting", 18000, Some(18000)),
                row("1100", "Bank", "bezitting", 905617, Some(905617)),
                row("1200", "Debiteuren", "bezitting", 30000, Some(32500)),
                row("0500", "Algemene reserve", "eigenVermogen", 800000, Some(800000)),
                row("0510", "Bestemmingsreserve lustrum", "eigenVermogen", 300000, Some(300000)),
                row("1410", "Te betalen declaraties", "schuld", 3617, None),
            ]),
            total => json!({ "debit": 1103617, "credit": 1103617 }),
        },
    )
}

/// Shows the year end of the boekjaar as one piece of work: the checklist, the kasopname, the
/// entries for nog te ontvangen and nog te betalen, and the jaarstukken (docs/ARCHITECTURE.md 4.9, 4.12).
pub async fn jaarafsluiting(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    render(
        "Fixtures/Jaarafsluiting",
        props! {
            shell => shell(&variant),
            "canBook" => matches!(variant.role.as_str(), "" | "penningmeester"),
            boekjaar => json!({ "year": "2025-2026", "end": "2026-08-31", "deadline": "2027-02-28", "status": "open" }),
            checks => json!([
                { "key": "teVerwerken", "done": false, "count": 4, "href": "/_fixtures/te-verwerken" },
                { "key": "kas", "done": true, "href": "/_fixtures/kas" },
                { "key": "voorraad", "done": false, "href": null },
                { "key": "debiteuren", "done": false, "count": 2, "href": "/_fixtures/rekening?nummer=1200" },
                { "key": "overlopend", "done": false, "href": null },
                { "key": "afschrijvingen", "done": true, "href": "/_fixtures/vaste-activa" },
            ]),
            accruals => json!([
                { "kind": "ontvangen", "description": "Subsidie faculteit 2025-2026", "account": "1230 Nog te ontvangen bedragen", "cents": 75000, "entry": null },
                { "kind": "betalen", "description": "Factuur drukwerk augustus", "account": "1440 Nog te betalen kosten", "cents": 12100, "entry": "2026-0002" },
            ]),
        },
    )
}
