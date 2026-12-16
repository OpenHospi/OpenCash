// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

//! The reports: grootboek, saldibalans, balans, staat van baten en lasten, the kostenplaatsen' budgets
//! the btw figures, each beside last year's figures, and the reserves (docs/ARCHITECTURE.md 4.12).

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
            saldo("0500", "Algemene reserve", "eigenVermogen", 0, 655617, -550000),
            saldo("0510", "Bestemmingsreserve lustrum", "eigenVermogen", 0, 300000, -300000),
            saldo("0520", "Reserve nieuwe tap", "eigenVermogen", 0, 250000, -250000),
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
                { "kind": "eigenVermogen", "lines": [line("0500", "Algemene reserve", 655617, 550000), line("0510", "Bestemmingsreserve lustrum", 300000, 300000), line("0520", "Reserve nieuwe tap", 250000, 250000)] },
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
            "passiva": [line("0500", "Algemene reserve", 655617, 550000), line("0510", "Bestemmingsreserve lustrum", 300000, 300000), line("0520", "Reserve nieuwe tap", 250000, 250000), line("1410", "Te betalen declaraties", 7000, 3617), line("1400", "Crediteuren", 185000, 0)],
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

/// The closed boekjaren, oldest first; 2025-2026 waits for its resultaatbestemming.
const CLOSED: [&str; 5] = ["2020-2021", "2021-2022", "2022-2023", "2023-2024", "2024-2025"];

/// A reserve: its account, name, purpose, the date the ALV decided it, the floor the ALV set, and
/// per closed boekjaar the addition and the withdrawal in cents.
struct Reserve {
    number: &'static str,
    name: &'static str,
    purpose: &'static str,
    decided: &'static str,
    floor: Option<i64>,
    moves: &'static [(&'static str, i64, i64)],
}

const ALGEMEEN: usize = 0;

const RESERVES: [Reserve; 3] = [
    Reserve {
        number: "0500",
        name: "Algemene reserve",
        purpose: "Buffer voor tegenvallers",
        decided: "2019-03-14",
        floor: Some(600000),
        moves: &[
            ("2020-2021", 300000, 0),
            ("2021-2022", 80000, 0),
            ("2022-2023", 60000, 40000),
            ("2023-2024", 90000, 0),
            ("2024-2025", 60000, 0),
        ],
    },
    Reserve {
        number: "0510",
        name: "Bestemmingsreserve lustrum",
        purpose: "Lustrum 2028",
        decided: "2024-03-12",
        floor: None,
        moves: &[("2023-2024", 150000, 0), ("2024-2025", 150000, 0)],
    },
    Reserve {
        number: "0520",
        name: "Reserve nieuwe tap",
        purpose: "Vervanging van de tap-installatie",
        decided: "2021-03-09",
        floor: None,
        moves: &[("2020-2021", 250000, 0)],
    },
];

/// The balance of a reserve at the end of the last closed boekjaar.
fn closing(reserve: &Reserve) -> i64 {
    reserve
        .moves
        .iter()
        .map(|(_, added, withdrawn)| added - withdrawn)
        .sum()
}

/// One movement row: begin, addition, withdrawal and end.
fn movement(year: &str, begin: i64, added: i64, withdrawn: i64) -> Value {
    json!({ "year": year, "begin": begin, "added": added, "withdrawn": withdrawn, "end": begin + added - withdrawn })
}

/// Shows every reserve with its ALV decision and its movement over all closed boekjaren; a
/// bestemmingsreserve without a movement in the last closed boekjaar says since when it is unused.
pub async fn reserves(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    let reserves: Vec<Value> = RESERVES
        .iter()
        .enumerate()
        .map(|(index, reserve)| {
            let mut begin = 0;
            let movements: Vec<Value> = CLOSED
                .iter()
                .skip_while(|year| reserve.moves.first().is_some_and(|first| first.0 != **year))
                .map(|year| {
                    let (added, withdrawn) = reserve
                        .moves
                        .iter()
                        .find(|move_| move_.0 == *year)
                        .map_or((0, 0), |move_| (move_.1, move_.2));
                    let row = movement(year, begin, added, withdrawn);
                    begin += added - withdrawn;
                    row
                })
                .collect();
            let last = reserve.moves.last().map(|move_| move_.0);
            let unused_since =
                (index != ALGEMEEN && last != CLOSED.last().copied()).then(|| last.map(|year| &year[5..]));
            json!({
                "number": reserve.number, "name": reserve.name, "purpose": reserve.purpose, "decided": reserve.decided,
                "general": index == ALGEMEEN, "balance": begin, "unusedSince": unused_since.flatten(),
                "floor": reserve.floor.map(|floor| json!({ "cents": floor, "below": begin < floor })),
                "movements": movements,
            })
        })
        .collect();
    render(
        "Fixtures/Reserves",
        props! {
            shell => shell(&variant),
            "canBook" => super::writes(&variant.role),
            reserves,
            open => json!({ "year": "2025-2026", "href": "/_fixtures/jaarafsluiting" }),
        },
    )
}

/// The proposed resultaatbestemming of the open boekjaar and the movement of the eigen vermogen it
/// gives: the additions and withdrawals the ALV decided, the rest to the algemene reserve.
// NOTE: no specification governs the proposal: our own design (docs/ARCHITECTURE.md 4.12). BW 2:361
// lid 1 counts the reserves as eigen vermogen; the jaarstukken show their movement.
pub(super) fn resultaatbestemming() -> (Value, Value) {
    let result = 95000;
    // Reserve, addition and withdrawal; the withdrawal is the lustrum costs on kostenplaats 330.
    let proposed = [(1, 150000, 184000)];
    let rest = result
        - proposed
            .iter()
            .map(|(_, added, withdrawn)| added - withdrawn)
            .sum::<i64>();
    let mut rows = Vec::new();
    for &(index, added, withdrawn) in &proposed {
        let name = RESERVES[index].name;
        rows.push(json!({ "kind": "toevoeging", "reserve": name, "cents": -added, "why": "Jaarlijkse toevoeging, besloten door de ALV" }));
        rows.push(
            json!({ "kind": "onttrekking", "reserve": name, "cents": withdrawn, "why": "Kosten 330 Lustrumcommissie" }),
        );
    }
    let bestemming = json!({ "year": "2025-2026", "result": result, "rows": rows, "rest": rest, "restTo": RESERVES[ALGEMEEN].name, "entry": null });
    let equity: Vec<Value> = RESERVES
        .iter()
        .enumerate()
        .map(|(index, reserve)| {
            let (added, withdrawn) = proposed
                .iter()
                .find(|row| row.0 == index)
                .map_or((0, 0), |row| (row.1, row.2));
            let added = if index == ALGEMEEN { added + rest.max(0) } else { added };
            let withdrawn = if index == ALGEMEEN {
                withdrawn - rest.min(0)
            } else {
                withdrawn
            };
            let mut row = movement("2025-2026", closing(reserve), added, withdrawn);
            row["name"] = json!(reserve.name);
            row
        })
        .collect();
    let sum = |key: &str| equity.iter().filter_map(|row| row[key].as_i64()).sum::<i64>();
    let total = movement("2025-2026", sum("begin"), sum("added"), sum("withdrawn"));
    (bestemming, json!({ "rows": equity, "total": total }))
}
