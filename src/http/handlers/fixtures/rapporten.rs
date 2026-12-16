// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

//! The reports: grootboek, saldibalans, balans, staat van baten en lasten, the kostenplaatsen' budgets
//! and the btw figures, each beside last year's figures (docs/ARCHITECTURE.md 4.12).

use laravel::inertia::{Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{Variant, kostenplaatsen, render, shell};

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

/// Narrows the saldibalans to one group of accounts (`?rekeningen=debiteuren`), and picks the btw
/// tijdvak and the rubriek whose lines show.
#[laravel::query]
pub struct ReportQuery {
    #[default]
    rekeningen: String,
    #[default]
    tijdvak: String,
    #[default]
    rubriek: String,
}

/// The btw tijdvakken, the latest first.
const TIJDVAKKEN: [&str; 2] = ["2026 K4", "2026 K3"];

/// The lines behind the btw figures of 2026 K3: rubriek, date, entry, description, account, omzet and btw.
type BtwLine = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    i64,
    i64,
);
const BTW_LINES: [BtwLine; 7] = [
    (
        "1a",
        "2026-09-12",
        "2026-0016",
        "Advertentie almanak",
        "8200 Sponsoring en partners",
        100000,
        21000,
    ),
    (
        "1a",
        "2026-09-26",
        "2026-0019",
        "Sponsorpakket partner",
        "8200 Sponsoring en partners",
        50000,
        10500,
    ),
    (
        "1b",
        "2026-09-26",
        "2026-0019",
        "Barverkoop september",
        "8300 Barverkoop",
        87500,
        7875,
    ),
    (
        "4b",
        "2026-09-20",
        "2026-0017",
        "Advertenties sociale media",
        "4400 Promotie",
        12000,
        2520,
    ),
    (
        "5b",
        "2026-09-20",
        "2026-0017",
        "Advertenties sociale media",
        "1510 Te verrekenen btw",
        0,
        2520,
    ),
    (
        "5b",
        "2026-09-25",
        "2026-0018",
        "Boodschappen borrel",
        "1510 Te verrekenen btw",
        0,
        721,
    ),
    (
        "5b",
        "2026-09-29",
        "2026-0020",
        "Drukwerk almanak",
        "1510 Te verrekenen btw",
        0,
        9209,
    ),
];

/// The aangifte omzetbelasting of one tijdvak, laid out like the form: its sections, each rubriek
/// with its omzet and its btw (null where the form has no field), 5a and 5b, and the total.
// NOTE: GSP OB aangifte & Suppletie 2025_3 (NT20): 509406 sums the btw of rubrieken 1 to 4 and
// 509408 is 509406 minus 509407; the section headings and codes are not in the vendored sources.
fn btw(query: &ReportQuery) -> Value {
    let tijdvak = TIJDVAKKEN
        .iter()
        .find(|t| **t == query.tijdvak)
        .copied()
        .unwrap_or(TIJDVAKKEN[1]);
    let lines: Vec<&BtwLine> = BTW_LINES.iter().filter(|_| tijdvak == "2026 K3").collect();
    let sum = |rubriek: &str, field: fn(&BtwLine) -> i64| {
        lines
            .iter()
            .filter(|line| line.0 == rubriek)
            .map(|line| field(line))
            .sum::<i64>()
    };
    let href = |rubriek: &str| {
        format!(
            "/_fixtures/rapporten/btw?tijdvak={}&rubriek={rubriek}",
            tijdvak.replace(' ', "+")
        )
    };
    let row = |rubriek: &str, base: bool, tax: bool| {
        let (omzet, btw) = (sum(rubriek, |line| line.5), sum(rubriek, |line| line.6));
        let used = lines.iter().any(|line| line.0 == rubriek);
        json!({ "rubriek": rubriek, "base": base.then_some(omzet), "btw": tax.then_some(btw), "href": used.then(|| href(rubriek)) })
    };
    let owed: i64 = ["1a", "1b", "1c", "1d", "2a", "4a", "4b"]
        .iter()
        .map(|rubriek| sum(rubriek, |line| line.6))
        .sum();
    let voorbelasting = sum("5b", |line| line.6);
    let drill = lines.iter().any(|line| line.0 == query.rubriek).then(|| {
        let shown: Vec<Value> = lines
            .iter()
            .filter(|line| line.0 == query.rubriek)
            .map(|&&(_, date, number, description, account, base, btw)| json!({ "date": date, "number": number, "description": description, "account": account, "base": base, "btw": btw }))
            .collect();
        json!({ "rubriek": query.rubriek, "lines": shown, "back": format!("/_fixtures/rapporten/btw?tijdvak={}", tijdvak.replace(' ', "+")) })
    });
    json!({
        "tijdvak": tijdvak,
        "tijdvakken": TIJDVAKKEN,
        "sections": [
            { "section": "1", "rows": [row("1a", true, true), row("1b", true, true), row("1c", true, true), row("1d", true, true), row("1e", true, false)] },
            { "section": "2", "rows": [row("2a", true, true)] },
            { "section": "3", "rows": [row("3a", true, false), row("3b", true, false), row("3c", true, false)] },
            { "section": "4", "rows": [row("4a", true, true), row("4b", true, true)] },
            { "section": "5", "rows": [
                { "rubriek": "5a", "base": null, "btw": owed, "href": null },
                { "rubriek": "5b", "base": null, "btw": voorbelasting, "href": (voorbelasting != 0).then(|| href("5b")) },
            ] },
        ],
        "total": owed - voorbelasting,
        "drill": drill,
    })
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

/// Shows one report of the boekjaar; every account line opens that account's page.
pub async fn show(
    Params(report): Params<String>,
    Query(query): Query<ReportQuery>,
    Query(variant): Query<Variant>,
) -> laravel::Result<Page> {
    let filter = (report == "saldibalans" && query.rekeningen == "debiteuren").then_some("debiteuren");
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
        "kostenplaatsen" => kostenplaatsen::report(&variant),
        "btw" => btw(&query),
        _ => return Err(laravel::abort(404)),
    };
    render(
        "Fixtures/Rapport",
        props! { shell => shell(&variant), report, filter, boekjaren => ["2026-2027", "2025-2026"], data },
    )
}
