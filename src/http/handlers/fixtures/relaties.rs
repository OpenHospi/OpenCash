// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The relaties of the synthetic vereniging: a long list to search and filter, and a member with
//! two boekjaren of lines.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{Variant, shell, writes};
use crate::http::handlers::relaties::{ListQuery, Openstaand, ShowQuery, Sort, Status};
use crate::http::table::{self, Facet, TableQuery};
use crate::models::RelatieKind;

const FIRST: [&str; 12] = [
    "Anna", "Bram", "Daan", "Eva", "Fleur", "Jesse", "Lotte", "Milan", "Noor", "Ruben", "Sanne", "Thijs",
];
const LAST: [&str; 11] = [
    "de Boer", "Bakker", "Dekker", "de Graaf", "Jansen", "Kok", "Meijer", "Mulder", "Smit", "Visser", "de Vries",
];
const OTHERS: [(&str, &str); 8] = [
    ("Drukkerij De Letter", "leverancier"),
    ("Sponsor Fietsenmaker", "sponsor"),
    ("Bakkerij Het Korenschoof", "leverancier"),
    ("Studentencafé De Kroeg", "leverancier"),
    ("Boekhandel Voorbeeld", "sponsor"),
    ("Reisbureau Excursie", "leverancier"),
    ("Sportschool Fit", "sponsor"),
    ("Gemeente Voorbeeld", "overig"),
];

/// The synthetic relaties, by name: 132 members, a few of them former members, and the others.
fn relaties() -> Vec<Value> {
    let mut all: Vec<Value> = FIRST
        .iter()
        .flat_map(|first| LAST.iter().map(move |last| format!("{first} {last}")))
        .enumerate()
        .map(|(place, name)| {
            let open = match place % 9 {
                0 => (2_500, 0),
                4 => (0, 1_875),
                7 => (4_250, 0),
                _ => (0, 0),
            };
            json!({
                "id": place + 1, "name": name, "kind": "lid", "inactive": place % 23 == 5,
                "receivable": open.0, "payable": open.1,
            })
        })
        .collect();
    all.extend(OTHERS.iter().enumerate().map(|(place, (name, kind))| {
        json!({
            "id": 200 + place, "name": name, "kind": kind, "inactive": false,
            "receivable": if *kind == "sponsor" { 50_000 } else { 0 },
            "payable": if *kind == "leverancier" { 12_540 } else { 0 },
        })
    }));
    all.sort_by_cached_key(|relatie| relatie["name"].as_str().unwrap_or_default().to_lowercase());
    all
}

/// The list of relaties, searched, filtered, counted, sorted and paged as the real list does.
pub async fn index(
    Query(variant): Query<Variant>,
    Query(list): Query<TableQuery>,
    Query(facets): Query<ListQuery>,
) -> laravel::Result<Page> {
    let wanted = list.search().map(str::to_lowercase);
    let sort = facets.sort;
    let mut soort = Facet::new(facets.soort);
    let mut open = Facet::new(facets.openstaand);
    let mut status = Facet::or(facets.status, &[Status::Actief]);
    let cents = |relatie: &Value, key: &str| relatie[key].as_i64().unwrap_or(0);
    let mut rows = Vec::new();
    for relatie in relaties() {
        let name = relatie["name"].as_str().unwrap_or_default().to_lowercase();
        if wanted.as_ref().is_some_and(|wanted| !name.contains(wanted)) {
            continue;
        }
        let kind: RelatieKind = serde_json::from_value(relatie["kind"].clone())?;
        let mut owed = Vec::new();
        if cents(&relatie, "receivable") != 0 {
            owed.push(Openstaand::TeOntvangen);
        }
        if cents(&relatie, "payable") != 0 {
            owed.push(Openstaand::TeBetalen);
        }
        let active = [if relatie["inactive"] == true {
            Status::Inactief
        } else {
            Status::Actief
        }];
        let keeps = [soort.keeps(&[kind]), open.keeps(&owed), status.keeps(&active)];
        if table::others(&keeps, 0) {
            soort.count(&[kind]);
        }
        if table::others(&keeps, 1) {
            open.count(&owed);
        }
        if table::others(&keeps, 2) {
            status.count(&active);
        }
        if keeps.iter().all(|keeps| *keeps) {
            rows.push(relatie);
        }
    }
    match sort {
        Sort::Naam => list.sort_by(&mut rows, |relatie| {
            relatie["name"].as_str().unwrap_or_default().to_lowercase()
        }),
        Sort::Soort => list.sort_by(&mut rows, |relatie| {
            relatie["kind"].as_str().unwrap_or_default().to_owned()
        }),
        Sort::TeOntvangen => list.sort_by(&mut rows, |relatie| cents(relatie, "receivable")),
        Sort::TeBetalen => list.sort_by(&mut rows, |relatie| cents(relatie, "payable")),
    }
    let counts = serde_json::Map::from_iter([
        ("soort".to_owned(), soort.json()),
        ("openstaand".to_owned(), open.json()),
        ("status".to_owned(), status.json()),
    ]);
    let (rows, state) = list.page(rows, sort, counts)?;

    Ok(inertia::render(
        "Relaties/Index",
        props! {
            shell => shell(&variant),
            rows,
            overig => Value::Null,
            table => state,
            canConfigure => writes(&variant.role),
        },
    ))
}

/// A member with the contributie, declaraties and payments of two boekjaren.
pub async fn show(Query(variant): Query<Variant>, Query(asked): Query<ShowQuery>) -> laravel::Result<Page> {
    let mut lines = Vec::new();
    let mut saldo = 0_i64;
    for (boekjaar, year) in [(2, 2025), (3, 2026)] {
        for (month, day, description, account, cents, documents) in [
            (9, 15, "Contributie", "1250 Vorderingen op leden", 6_500, json!([])),
            (
                10,
                2,
                "Betaling contributie",
                "1250 Vorderingen op leden",
                -6_500,
                json!([]),
            ),
            (
                10,
                21,
                "Declaratie boodschappen borrel",
                "1610 Te betalen declaraties",
                -4_235,
                json!([{ "id": 11, "name": "bon-albert-heijn.jpg" }]),
            ),
            (
                10,
                28,
                "Uitbetaling declaraties",
                "1610 Te betalen declaraties",
                4_235,
                json!([]),
            ),
            (
                11,
                14,
                "Ouderavond kaartjes",
                "1250 Vorderingen op leden",
                1_500,
                json!([]),
            ),
            (
                11,
                30,
                "Declaratie drukwerk almanak",
                "1610 Te betalen declaraties",
                -12_890,
                json!([{ "id": 12, "name": "factuur-drukkerij.pdf" }, { "id": 13, "name": "offerte-drukkerij.pdf" }]),
            ),
            (
                12,
                5,
                "Uitbetaling declaraties",
                "1610 Te betalen declaraties",
                12_890,
                json!([]),
            ),
            (12, 12, "Gala kaartje", "1250 Vorderingen op leden", 4_500, json!([])),
        ] {
            saldo = super::total([saldo, cents])?;
            if asked
                .boekjaar
                .is_some_and(|asked| asked.to_string() != boekjaar.to_string())
            {
                continue;
            }
            lines.push(json!({
                "entry": lines.len() + 40, "number": format!("{year}-{:04}", lines.len() + 40),
                "date": format!("{year}-{month:02}-{day:02}"), "description": description, "account": account,
                "cents": cents, "saldo": saldo, "documents": documents,
            }));
        }
    }
    let debit = super::total(
        lines
            .iter()
            .filter_map(|line| line["cents"].as_i64().filter(|cents| *cents > 0)),
    )?;
    let credit = -super::total(
        lines
            .iter()
            .filter_map(|line| line["cents"].as_i64().filter(|cents| *cents < 0)),
    )?;

    Ok(inertia::render(
        "Relaties/Show",
        props! {
            shell => shell(&variant),
            relatie => json!({
                "id": 1, "name": "Sanne de Boer", "kind": "lid", "iban": "NL61 TEST 0001 2345 67",
                "inactive": false, "memberNumber": "1042", "member": true,
            }),
            open => json!({ "receivable": 12_000, "payable": 0 }),
            lines,
            totals => json!({ "debit": debit, "credit": credit, "net": super::minus(debit, credit)? }),
            years => json!([{ "id": 3, "label": "2026-2027" }, { "id": 2, "label": "2025-2026" }]),
            query => json!({ "boekjaar": asked.boekjaar, "zoek": Value::Null }),
            canConfigure => writes(&variant.role),
        },
    ))
}
