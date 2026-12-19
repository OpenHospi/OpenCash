// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The reports: grootboek, saldibalans, balans, staat van baten en lasten, the kostenplaatsen' budgets
//! the btw figures, each beside last year's figures, and the reserves (docs/ARCHITECTURE.md 4.12).

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil::date;
use serde_json::{Value, json};

use crate::rules::{BtwForm, BtwRubriek};

use super::{Variant, kostenplaatsen, shell};

/// An account line of the balans or the staat, beside last year's amount; the number is the id.
fn line(number: &str, name: &str, cents: i64, previous: i64) -> Value {
    json!({ "id": number.parse::<u32>().ok(), "number": number, "name": name, "cents": cents, "previous": previous })
}

/// The boekjaar select of a report: this boekjaar and the one before.
fn boekjaren() -> Value {
    json!({ "list": [{ "id": 3, "label": "2026-2027" }, { "id": 2, "label": "2025-2026" }], "shown": 3 })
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
            saldo("0500", "Algemene reserve", "eigenVermogen", 0, 605617, -500000),
            saldo("0510", "Bestemmingsreserve lustrum", "eigenVermogen", 0, 300000, -300000),
            saldo("0520", "Reserve nieuwe tap", "eigenVermogen", 0, 250000, -250000),
            saldo("0530", "Reserve jubileumboek", "eigenVermogen", 0, 50000, -50000),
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

/// Picks the version of the budget report, and the btw tijdvak by its first day and the rubriek
/// whose lines show.
#[laravel::query]
pub struct ReportQuery {
    #[default]
    versie: String,
    #[default]
    tijdvak: String,
    #[default]
    rubriek: String,
}

/// The btw tijdvakken by their first and last day, the latest first.
const TIJDVAKKEN: [(&str, &str); 2] = [("2026-10-01", "2026-12-31"), ("2026-07-01", "2026-09-30")];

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
// NOTE: GSP OB aangifte & Suppletie 2025_3: 509406 (5a) sums the btw of rubrieken 1 to 4 and 509408
// is 509406 minus 509407 (5b); the layout comes from the generated BtwForm of the tijdvak's year.
fn btw(query: &ReportQuery) -> Value {
    let (from, to) = TIJDVAKKEN
        .iter()
        .find(|tijdvak| tijdvak.0 == query.tijdvak)
        .copied()
        .unwrap_or(TIJDVAKKEN[1]);
    // Both fixture tijdvakken lie in 2026, whose ODB package is vendored.
    let Some(form) = BtwForm::on(date(2026, 7, 1)) else {
        return Value::Null;
    };
    let lines: Vec<&BtwLine> = BTW_LINES.iter().filter(|_| from == "2026-07-01").collect();
    let sum = |rubriek: &str, field: fn(&BtwLine) -> i64| {
        lines
            .iter()
            .filter(|line| line.0 == rubriek)
            .map(|line| field(line))
            .sum::<i64>()
    };
    let href = |rubriek: &str| format!("/_fixtures/rapporten/btw?tijdvak={from}&rubriek={rubriek}");
    let owed: i64 = form
        .rubrieken()
        .filter(|rubriek| rubriek.btw.is_some() && !rubriek.code.starts_with('5'))
        .map(|rubriek| sum(rubriek.code, |line| line.6))
        .sum();
    let voorbelasting = sum("5b", |line| line.6);
    let row = |rubriek: &BtwRubriek| {
        let (omzet, btw) = match rubriek.code {
            "5a" => (0, owed),
            code => (sum(code, |line| line.5), sum(code, |line| line.6)),
        };
        let used = lines.iter().any(|line| line.0 == rubriek.code);
        json!({
            "rubriek": rubriek.code,
            "base": rubriek.omzet.map(|_| omzet),
            "btw": rubriek.btw.map(|_| btw),
            "href": used.then(|| href(rubriek.code)),
        })
    };
    let sections: Vec<Value> = form
        .sections
        .iter()
        .map(|section| json!({ "section": section.number, "rows": section.rubrieken.iter().map(row).collect::<Vec<_>>() }))
        .collect();
    let drill = lines.iter().any(|line| line.0 == query.rubriek).then(|| {
        let shown: Vec<Value> = lines
            .iter()
            .filter(|line| line.0 == query.rubriek)
            .map(|&&(_, date, number, description, account, base, btw)| json!({ "id": number[5..].parse::<u32>().ok(), "date": date, "number": number, "description": description, "account": account, "base": base, "btw": btw }))
            .collect();
        json!({ "rubriek": query.rubriek, "lines": shown, "back": format!("/_fixtures/rapporten/btw?tijdvak={from}") })
    });
    json!({
        "tijdvak": { "from": from, "to": to },
        "tijdvakken": TIJDVAKKEN.map(|(from, to)| json!({ "from": from, "to": to })),
        "sections": sections,
        "total": owed - voorbelasting,
        "drill": drill,
    })
}

/// Shows one report of the boekjaar as its real page; every account line opens that account's page.
pub async fn show(
    Params(report): Params<String>,
    Query(query): Query<ReportQuery>,
    Query(variant): Query<Variant>,
) -> laravel::Result<Page> {
    let shell = shell(&variant);
    let prior = json!({ "label": "2025-2026" });
    let group = |heading: &str, lines: Value| json!({ "heading": heading, "lines": lines });
    Ok(match report.as_str() {
        "grootboek" => {
            let lines = |lines: &[(&str, &str, i64, i64)]| -> Vec<Value> {
                lines
                    .iter()
                    .map(|&(number, name, cents, previous)| json!({ "id": number.parse::<u32>().ok(), "number": number, "name": name, "cents": cents, "previous": previous }))
                    .collect()
            };
            inertia::render(
                "Rapporten/Grootboek",
                props! {
                    shell,
                    boekjaren => boekjaren(),
                    groups => json!([
                        { "kind": "bezitting", "lines": lines(&[("0100", "Inventaris", 120000, 150000), ("1000", "Kas", 23050, 18000), ("1100", "Bank", 1209567, 905617), ("1200", "Debiteuren", 45000, 30000)]) },
                        { "kind": "eigenVermogen", "lines": lines(&[("0500", "Algemene reserve", 605617, 500000), ("0510", "Bestemmingsreserve lustrum", 300000, 300000), ("0520", "Reserve nieuwe tap", 250000, 250000), ("0530", "Reserve jubileumboek", 50000, 50000)]) },
                        { "kind": "schuld", "lines": lines(&[("1410", "Te betalen declaraties", 7000, 3617), ("1400", "Crediteuren", 185000, 0)]) },
                        { "kind": "baten", "lines": lines(&[("8000", "Contributie", 1250000, 1180000), ("8200", "Sponsoring en partners", 150000, 175000), ("8100", "Deelnemersbijdragen activiteiten", 87500, 92000)]) },
                        { "kind": "lasten", "lines": lines(&[("4010", "Eten en drinken", 91240, 78500), ("4300", "Drukwerk", 98000, 102000), ("4020", "Vervoer, reis en verblijf", 145000, 0), ("4600", "Bankkosten", 12950, 11500)]) },
                    ]),
                    prior,
                },
            )
        }
        "saldibalans" => {
            let mut balance = saldibalans();
            let rows: Vec<Value> = balance["rows"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|row| {
                    let number = row["number"].as_str().unwrap_or_default();
                    json!({ "id": number.parse::<u32>().ok(), "number": number, "name": row["name"], "kind": row["kind"],
                            "debit": row["debit"], "credit": row["credit"], "unappropriated": null, "previous": row["previous"] })
                })
                .collect();
            inertia::render(
                "Rapporten/Saldibalans",
                props! { shell, boekjaren => boekjaren(), rows, total => balance["total"].take(), prior, filter => Value::Null },
            )
        }
        "balans" => inertia::render(
            "Rapporten/Balans",
            props! {
                shell,
                boekjaren => boekjaren(),
                activa => json!([
                    group("Materiële vaste activa", json!([line("0100", "Inventaris", 120000, 150000)])),
                    group("Vorderingen", json!([line("1200", "Debiteuren", 45000, 30000)])),
                    group("Liquide middelen", json!([line("1000", "Kas", 23050, 18000), line("1100", "Bank", 1209567, 905617)])),
                ]),
                passiva => json!([
                    group("Eigen vermogen", json!([line("0500", "Algemene reserve", 605617, 500000), line("0510", "Bestemmingsreserve lustrum", 300000, 300000), line("0520", "Reserve nieuwe tap", 250000, 250000), line("0530", "Reserve jubileumboek", 50000, 50000)])),
                    group("Kortlopende schulden", json!([line("1410", "Te betalen declaraties", 7000, 3617), line("1400", "Crediteuren", 185000, 0)])),
                ]),
                totals => json!({ "activa": 1397617, "passiva": 1397617, "previous": { "activa": 1103617, "passiva": 1103617 } }),
                prior,
                floor => json!({ "cents": 600000, "reserve": 605617, "below": false }),
            },
        ),
        "resultaat" => inertia::render(
            "Rapporten/StaatVanBatenEnLasten",
            props! {
                shell,
                boekjaren => boekjaren(),
                baten => json!([
                    group("Opbrengsten", json!([line("8000", "Contributie", 1250000, 1180000), line("8200", "Sponsoring en partners", 150000, 175000), line("8100", "Deelnemersbijdragen activiteiten", 87500, 92000)])),
                ]),
                lasten => json!([
                    group("Kosten van activiteiten", json!([line("4010", "Eten en drinken", 91240, 78500), line("4300", "Drukwerk", 98000, 102000), line("4020", "Vervoer, reis en verblijf", 145000, 0)])),
                    group("Financiële lasten", json!([line("4600", "Bankkosten", 12950, 11500)])),
                ]),
                totals => json!({ "baten": 1487500, "lasten": 347190, "result": 1140310,
                                  "previous": { "baten": 1447000, "lasten": 192000, "result": 1255000 } }),
                prior,
                bestemming => json!([{ "id": 510, "number": "0510", "name": "Bestemmingsreserve lustrum", "cents": 150000 }]),
            },
        ),
        "kostenplaatsen" => {
            let mut data = kostenplaatsen::report(&variant, &query.versie);
            inertia::render(
                "Rapporten/Kostenplaatsen",
                props! {
                    shell,
                    boekjaren => boekjaren(),
                    versions => data["versions"].take(),
                    version => data["version"].take(),
                    shown => data["shown"].take(),
                    kostenplaatsen => data["rows"].take(),
                    onvoorzien => data["onvoorzien"].take(),
                    total => data["total"].take(),
                    reserveringen => data["reserveringen"].take(),
                },
            )
        }
        "btw" => {
            let mut data = btw(&query);
            inertia::render(
                "Rapporten/Btw",
                props! {
                    shell,
                    tijdvak => data["tijdvak"].take(),
                    tijdvakken => data["tijdvakken"].take(),
                    sections => data["sections"].take(),
                    total => data["total"].take(),
                    drill => data["drill"].take(),
                    btwId => "NL123456789B01",
                },
            )
        }
        _ => return Err(laravel::abort(404)),
    })
}

/// The closed boekjaren, oldest first; 2025-2026 waits for its resultaatbestemming.
const CLOSED: [&str; 5] = ["2020-2021", "2021-2022", "2022-2023", "2023-2024", "2024-2025"];

/// The open boekjaar.
const OPEN: &str = "2025-2026";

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

const RESERVES: [Reserve; 4] = [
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
            ("2024-2025", 10000, 0),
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
    Reserve {
        number: "0530",
        name: "Reserve jubileumboek",
        purpose: "Jubileumboek 2030",
        decided: "2020-03-12",
        floor: None,
        moves: &[("2020-2021", 50000, 0)],
    },
];

/// Herbestemmingen in the open boekjaar: from, to, cents, decision date and who decided. Each is a
/// transfer between two equity accounts on that date, outside the resultaatbestemming.
const REDESIGNATIONS: [(usize, usize, i64, &str, &str); 1] = [(2, 1, 250000, "2026-03-10", "alv")];

/// The balance of a reserve at the end of the last closed boekjaar.
fn closing(reserve: &Reserve) -> i64 {
    reserve
        .moves
        .iter()
        .map(|(_, added, withdrawn)| added - withdrawn)
        .sum()
}

/// What the herbestemmingen of the open boekjaar move into a reserve, out of it negative.
fn moved(index: usize) -> i64 {
    REDESIGNATIONS
        .iter()
        .map(|&(from, to, cents, ..)| {
            if to == index {
                cents
            } else if from == index {
                -cents
            } else {
                0
            }
        })
        .sum()
}

/// One movement row: begin, addition, withdrawal, herbestemming and end.
fn movement(year: &str, begin: i64, added: i64, withdrawn: i64, moved: i64) -> Value {
    json!({ "year": year, "begin": begin, "added": added, "withdrawn": withdrawn, "moved": moved, "end": begin + added - withdrawn + moved })
}

/// Shows every reserve with its ALV decision and its movement over all boekjaren, the open one with
/// its herbestemmingen; a bestemmingsreserve without a movement in two closed boekjaren says since
/// when it is unused.
pub async fn reserves(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    let reserves: Vec<Value> = RESERVES
        .iter()
        .enumerate()
        .map(|(index, reserve)| {
            let mut begin = 0;
            let mut movements: Vec<Value> = CLOSED
                .iter()
                .skip_while(|year| reserve.moves.first().is_some_and(|first| first.0 != **year))
                .map(|year| {
                    let (added, withdrawn) = reserve
                        .moves
                        .iter()
                        .find(|move_| move_.0 == *year)
                        .map_or((0, 0), |move_| (move_.1, move_.2));
                    let row = movement(year, begin, added, withdrawn, 0);
                    begin += added - withdrawn;
                    row
                })
                .collect();
            let moved = moved(index);
            let mut open = movement(OPEN, begin, 0, 0, moved);
            open["open"] = json!(true);
            movements.push(open);
            begin += moved;
            let last = reserve.moves.last().map(|move_| move_.0);
            // Unused after two closed boekjaren without a movement and none in the open one.
            let quiet = moved == 0
                && last
                    .and_then(|year| CLOSED.iter().position(|closed| *closed == year))
                    .is_some_and(|at| CLOSED.len() - 1 - at >= 2);
            let unused_since = (index != ALGEMEEN && quiet).then(|| last.map(|year| &year[5..]));
            let last_moved = if moved == 0 { last } else { Some(OPEN) };
            json!({
                "number": reserve.number, "name": reserve.name, "purpose": reserve.purpose, "decided": reserve.decided,
                "general": index == ALGEMEEN, "balance": begin, "lastMoved": last_moved, "unusedSince": unused_since.flatten(),
                "floor": reserve.floor.map(|floor| json!({ "cents": floor, "below": begin < floor })),
                "movements": movements,
            })
        })
        .collect();
    let redesignations: Vec<Value> = REDESIGNATIONS
        .iter()
        .map(|&(from, to, cents, date, by)| json!({ "from": RESERVES[from].name, "to": RESERVES[to].name, "cents": cents, "date": date, "by": by }))
        .collect();
    Ok(inertia::render(
        "Fixtures/Reserves",
        props! {
            shell => shell(&variant),
            "canBook" => super::writes(&variant.role),
            reserves,
            redesignations,
            open => json!({ "year": OPEN, "href": "/_fixtures/jaarafsluiting" }),
        },
    ))
}

/// The proposed resultaatbestemming of the open boekjaar and the movement of the eigen vermogen it
/// gives: the additions and withdrawals the ALV decided, the rest to the algemene reserve, and the
/// herbestemmingen beside them.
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
    let bestemming = json!({ "year": OPEN, "result": result, "rows": rows, "rest": rest, "restTo": RESERVES[ALGEMEEN].name, "entry": null });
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
            let mut row = movement(OPEN, closing(reserve), added, withdrawn, moved(index));
            row["name"] = json!(reserve.name);
            row
        })
        .collect();
    let sum = |key: &str| equity.iter().filter_map(|row| row[key].as_i64()).sum::<i64>();
    let total = movement(OPEN, sum("begin"), sum("added"), sum("withdrawn"), sum("moved"));
    (bestemming, json!({ "rows": equity, "total": total }))
}
