// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

//! The reports: grootboek, saldibalans, balans, staat van baten en lasten, the commissies' budgets
//! and the btw figures, each beside last year's figures (docs/ARCHITECTURE.md 4.12).

use laravel::inertia::{Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{Variant, render, shell};

fn line(number: &str, name: &str, cents: i64, previous: i64) -> Value {
    json!({ "number": number, "name": name, "cents": cents, "previous": previous })
}

fn budgeted(number: &str, name: &str, budget: i64, actual: i64) -> Value {
    json!({ "number": number, "name": name, "budget": budget, "cents": actual })
}

/// A saldibalans row: the account, its kind and its debit or credit balance this year and last.
fn saldo(number: &str, name: &str, kind: &str, debit: i64, credit: i64, previous: i64) -> Value {
    json!({ "number": number, "name": name, "kind": kind, "debit": debit, "credit": credit, "previous": previous })
}

/// The saldibalans of the boekjaar; the kascommissie's overview shows it too.
pub(super) fn saldibalans() -> Value {
    json!({
        "rows": [
            saldo("0100", "Inventaris", "bezitting", 120000, 0, 150000),
            saldo("1000", "Kas", "bezitting", 23050, 0, 18000),
            saldo("1100", "Bank", "bezitting", 1209567, 0, 905617),
            saldo("1200", "Debiteuren", "bezitting", 45000, 0, 30000),
            saldo("0500", "Algemene reserve", "eigenVermogen", 0, 905617, -800000),
            saldo("0510", "Bestemmingsreserve lustrum", "eigenVermogen", 0, 300000, -300000),
            saldo("1410", "Te betalen declaraties", "schuld", 0, 7000, -3617),
            saldo("1400", "Crediteuren", "schuld", 0, 185000, 0),
            saldo("8000", "Contributie", "baten", 0, 1250000, -1180000),
            saldo("8200", "Sponsoring en partners", "baten", 0, 150000, -175000),
            saldo("8100", "Deelnemersbijdragen activiteiten", "baten", 0, 87500, -92000),
            saldo("4010", "Eten en drinken", "lasten", 91240, 0, 78500),
            saldo("4300", "Drukwerk", "lasten", 98000, 0, 102000),
            saldo("4020", "Vervoer, reis en verblijf", "lasten", 145000, 0, 0),
            saldo("4600", "Bankkosten", "lasten", 12950, 0, 11500),
        ],
        "total": { "debit": 2987117, "credit": 2885117 },
    })
}

/// Narrows the saldibalans to one group of accounts (`?rekeningen=debiteuren`).
#[laravel::query]
pub struct ReportQuery {
    #[default]
    rekeningen: String,
}

/// Keeps the saldibalans rows of the debiteuren (rubriek 12) and totals them again.
fn debiteuren(mut balance: Value) -> Value {
    let rows: Vec<Value> = balance["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| row["number"].as_str().is_some_and(|number| number.starts_with("12")))
        .cloned()
        .collect();
    let sum = |side: &str| rows.iter().filter_map(|row| row[side].as_i64()).sum::<i64>();
    balance["total"] = json!({ "debit": sum("debit"), "credit": sum("credit") });
    balance["rows"] = Value::Array(rows);
    balance
}

/// Shows one report of the boekjaar; every account line opens that account's page. A
/// commissie-penningmeester and a commissielid see only their own commissie.
pub async fn show(
    Params(report): Params<String>,
    Query(query): Query<ReportQuery>,
    Query(variant): Query<Variant>,
) -> laravel::Result<Page> {
    let filter = (report == "saldibalans" && query.rekeningen == "debiteuren").then_some("debiteuren");
    let own_commissie = matches!(variant.role.as_str(), "commissiePenningmeester" | "commissielid");
    let data = match report.as_str() {
        "grootboek" => json!({
            "groups": [
                { "kind": "bezitting", "lines": [line("0100", "Inventaris", 120000, 150000), line("1000", "Kas", 23050, 18000), line("1100", "Bank", 1209567, 905617), line("1200", "Debiteuren", 45000, 30000)] },
                { "kind": "eigenVermogen", "lines": [line("0500", "Algemene reserve", 905617, 800000), line("0510", "Bestemmingsreserve lustrum", 300000, 300000)] },
                { "kind": "schuld", "lines": [line("1410", "Te betalen declaraties", 7000, 3617), line("1400", "Crediteuren", 185000, 0)] },
                { "kind": "baten", "lines": [line("8000", "Contributie", 1250000, 1180000), line("8200", "Sponsoring en partners", 150000, 175000), line("8100", "Deelnemersbijdragen activiteiten", 87500, 92000)] },
                { "kind": "lasten", "lines": [line("4010", "Eten en drinken", 91240, 78500), line("4300", "Drukwerk", 98000, 102000), line("4020", "Vervoer, reis en verblijf", 145000, 0), line("4600", "Bankkosten", 12950, 11500)] },
            ],
        }),
        "saldibalans" if filter.is_some() => debiteuren(saldibalans()),
        "saldibalans" => saldibalans(),
        "balans" => json!({
            "activa": [line("0100", "Inventaris", 120000, 150000), line("1000", "Kas", 23050, 18000), line("1100", "Bank", 1209567, 905617), line("1200", "Debiteuren", 45000, 30000)],
            "activaTotal": { "cents": 1397617, "previous": 1103617 },
            "passiva": [line("0500", "Algemene reserve", 905617, 800000), line("0510", "Bestemmingsreserve lustrum", 300000, 300000), line("1410", "Te betalen declaraties", 7000, 3617), line("1400", "Crediteuren", 185000, 0)],
            "passivaTotal": { "cents": 1397617, "previous": 1103617 },
        }),
        "resultaat" => json!({
            "baten": [budgeted("8000", "Contributie", 1200000, 1250000), budgeted("8200", "Sponsoring en partners", 200000, 150000), budgeted("8100", "Deelnemersbijdragen activiteiten", 100000, 87500)],
            "batenTotal": { "budget": 1500000, "cents": 1487500 },
            "lasten": [budgeted("4010", "Eten en drinken", 80000, 91240), budgeted("4300", "Drukwerk", 150000, 98000), budgeted("4020", "Vervoer, reis en verblijf", 120000, 145000), budgeted("4600", "Bankkosten", 15000, 12950)],
            "lastenTotal": { "budget": 365000, "cents": 347190 },
            "result": { "budget": 1135000, "cents": 1140310 },
        }),
        "commissies" if own_commissie => json!({
            "rows": [{ "commissie": "Almanakcommissie", "budget": 150000, "booked": 98000, "left": 52000, "percent": 65 }],
            "lines": if variant.role == "commissiePenningmeester" {
                json!([
                    { "date": "2026-10-03", "description": "Drukwerk almanak", "cents": -25400 },
                    { "date": "2026-09-12", "description": "Advertentie almanak", "cents": 15000 },
                    { "date": "2026-09-04", "description": "Drukproef omslag", "cents": -87600 },
                ])
            } else {
                Value::Null
            },
        }),
        "commissies" => json!({
            "rows": [
                { "commissie": "Algemeen", "budget": 450000, "booked": 212350, "left": 237650, "percent": 47 },
                { "commissie": "Almanakcommissie", "budget": 150000, "booked": 98000, "left": 52000, "percent": 65 },
                { "commissie": "Activiteitencommissie", "budget": 80000, "booked": 91240, "left": -11240, "percent": 114 },
                { "commissie": "Studiereiscommissie", "budget": 120000, "booked": 57500, "left": 62500, "percent": 48 },
            ],
            "total": { "budget": 800000, "booked": 459090, "left": 340910 },
        }),
        "btw" => json!({
            "periods": ["2026 K3", "2026 K4"],
            "rows": [
                { "rubriek": "1a", "base": 150000, "btw": 31500 },
                { "rubriek": "1b", "base": 87500, "btw": 7875 },
                { "rubriek": "5a", "btw": 39375 },
                { "rubriek": "5b", "btw": 12450 },
                { "rubriek": "5c", "btw": 26925 },
            ],
        }),
        _ => return Err(laravel::abort(404)),
    };
    render(
        "Fixtures/Rapport",
        props! { shell => shell(&variant), report, filter, boekjaren => ["2026-2027", "2025-2026"], data },
    )
}
