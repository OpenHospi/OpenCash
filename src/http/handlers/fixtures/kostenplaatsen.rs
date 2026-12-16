// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

//! The kostenplaatsen with their figures, subkostenplaatsen and lines, for the report, the Overzicht
//! and each kostenplaats's own page (docs/ARCHITECTURE.md 4.5).

use laravel::inertia::{Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{SUBKOSTENPLAATSEN, Variant, numbered, render, shell};

/// A kostenplaats: id, number, name, whether it is a commissie and whether it is active.
type Place = (u32, &'static str, &'static str, bool, bool);

/// Its budget, its net booked costs and those of the previous boekjaar, in cents.
type Figures = (i64, i64, i64);

/// The kostenplaatsen in number order; the inactive Lustrumcommissie only has last year's figures.
const PLACES: [(Place, Figures); 7] = [
    ((1, "100", "Algemeen", false, true), (450000, 212350, 198000)),
    ((5, "210", "Borrel", false, true), (40000, 31500, 28500)),
    ((6, "220", "Bar", false, true), (30000, 12000, 14000)),
    ((3, "310", "Activiteitencommissie", true, true), (80000, 91240, 86000)),
    ((4, "320", "Reiscommissie", true, true), (120000, 57500, 61000)),
    ((7, "330", "Lustrumcommissie", true, false), (0, 0, 184000)),
    ((2, "340", "Almanakcommissie", true, true), (150000, 98000, 104500)),
];

/// Kostenplaats, subkostenplaats (none: zonder subkostenplaats), baten and lasten, in cents.
const SPLIT: [(u32, Option<&str>, i64, i64); 11] = [
    (1, None, 1250000, 1462350),
    (2, None, 15000, 113000),
    (3, Some("Gala"), 87500, 140000),
    (3, Some("Introweek"), 0, 35240),
    (3, None, 0, 3500),
    (4, Some("Studiereis"), 240000, 290000),
    (4, None, 0, 7500),
    (5, Some("Borrel november"), 12000, 28000),
    (5, Some("Borrel december"), 9500, 22000),
    (5, None, 0, 3000),
    (6, None, 45000, 57000),
];

/// Kostenplaats, subkostenplaats, entry, date, description, account and amount (baten positive).
type Line = (
    u32,
    Option<&'static str>,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    i64,
);
const LINES: [Line; 17] = [
    (
        1,
        None,
        "2026-0024",
        "2026-10-02",
        "Contributie oktober",
        "8000 Contributie",
        125000,
    ),
    (
        1,
        None,
        "2026-0021",
        "2026-09-30",
        "Bankkosten september",
        "4600 Bankkosten",
        -1295,
    ),
    (
        2,
        None,
        "2026-0025",
        "2026-10-03",
        "Drukwerk almanak",
        "4300 Drukwerk",
        -25400,
    ),
    (
        2,
        None,
        "2026-0016",
        "2026-09-12",
        "Advertentie almanak",
        "8200 Sponsoring en partners",
        15000,
    ),
    (
        3,
        Some("Gala"),
        "2026-0031",
        "2026-11-14",
        "Diner gala",
        "4010 Eten en drinken",
        -140000,
    ),
    (
        3,
        Some("Gala"),
        "2026-0030",
        "2026-11-10",
        "Kaartverkoop gala",
        "8100 Deelnemersbijdragen activiteiten",
        87500,
    ),
    (
        3,
        Some("Introweek"),
        "2026-0012",
        "2026-09-05",
        "Kampterrein introweek",
        "4020 Vervoer, reis en verblijf",
        -35240,
    ),
    (
        3,
        None,
        "2026-0009",
        "2026-09-02",
        "Slingers en ballonnen",
        "4040 Materialen en decoratie",
        -3500,
    ),
    (
        4,
        Some("Studiereis"),
        "2026-0028",
        "2026-10-20",
        "Bijdragen studiereis",
        "8100 Deelnemersbijdragen activiteiten",
        240000,
    ),
    (
        4,
        Some("Studiereis"),
        "2026-0022",
        "2026-10-01",
        "Hostel Gent",
        "4020 Vervoer, reis en verblijf",
        -145000,
    ),
    (
        4,
        Some("Studiereis"),
        "2026-0020",
        "2026-09-28",
        "Bus studiereis Gent",
        "4020 Vervoer, reis en verblijf",
        -145000,
    ),
    (
        4,
        None,
        "2026-0018",
        "2026-09-20",
        "Flyers studiereis",
        "4300 Drukwerk",
        -7500,
    ),
    (
        5,
        Some("Borrel november"),
        "2026-0033",
        "2026-11-28",
        "Boodschappen borrel",
        "4010 Eten en drinken",
        -28000,
    ),
    (
        5,
        Some("Borrel november"),
        "2026-0034",
        "2026-11-28",
        "Bijdragen borrel",
        "8100 Deelnemersbijdragen activiteiten",
        12000,
    ),
    (
        5,
        Some("Borrel december"),
        "2026-0040",
        "2026-12-12",
        "Boodschappen borrel",
        "4010 Eten en drinken",
        -22000,
    ),
    (
        5,
        Some("Borrel december"),
        "2026-0041",
        "2026-12-12",
        "Bijdragen borrel",
        "8100 Deelnemersbijdragen activiteiten",
        9500,
    ),
    (
        5,
        None,
        "2026-0011",
        "2026-09-04",
        "Bekers",
        "4040 Materialen en decoratie",
        -3000,
    ),
];

fn href(id: u32) -> String {
    format!("/_fixtures/kostenplaatsen/{id}")
}

/// Baten, lasten and saldo of one kostenplaats, from its lines.
fn totals(id: u32) -> (i64, i64) {
    SPLIT
        .iter()
        .filter(|row| row.0 == id)
        .fold((0, 0), |(b, l), row| (b + row.2, l + row.3))
}

/// The subkostenplaatsen of a kostenplaats with their figures and "Zonder subkostenplaats" last, or null
/// when the vereniging has them off or the kostenplaats has none.
fn split(variant: &Variant, id: u32) -> Value {
    let rows: Vec<_> = SPLIT
        .iter()
        .filter(|row| row.0 == id && (row.2, row.3) != (0, 0))
        .collect();
    if variant.subkostenplaatsen == "uit" || rows.iter().all(|row| row.1.is_none()) {
        return Value::Null;
    }
    rows.iter()
        .map(|&&(_, name, baten, lasten)| {
            let query = name.map_or("zonder".to_owned(), |name| name.replace(' ', "+"));
            let number = name.and_then(|name| SUBKOSTENPLAATSEN.iter().find(|sub| sub.2 == name)).map(|sub| sub.1);
            json!({ "number": number, "name": name, "baten": baten, "lasten": lasten, "saldo": baten - lasten, "href": format!("{}?subkostenplaats={query}", href(id)) })
        })
        .collect()
}

/// The rows of the Kostenplaatsen report: budget, booked and what is left, each expanding to its
/// subkostenplaatsen. The parts sum to the kostenplaats (docs/ARCHITECTURE.md 4.5).
pub fn report(variant: &Variant) -> Value {
    let rows: Vec<Value> = PLACES
        .iter()
        .map(|&((id, number, name, _, active), (budget, booked, previous))| {
            let percent = if budget == 0 { 0 } else { booked * 100 / budget };
            json!({ "number": number, "kostenplaats": name, "active": active, "href": href(id), "budget": budget, "booked": booked, "left": budget - booked, "percent": percent, "previous": previous, "subkostenplaatsen": split(variant, id) })
        })
        .collect();
    let (budget, booked, previous) = PLACES.iter().fold((0, 0, 0), |(b, k, p), (_, figures)| {
        (b + figures.0, k + figures.1, p + figures.2)
    });
    json!({ "rows": rows, "total": { "budget": budget, "booked": booked, "left": budget - booked, "previous": previous } })
}

/// The active commissies among the kostenplaatsen, for their cards on the Overzicht.
pub fn commissies() -> Value {
    PLACES
        .iter()
        .filter(|((.., commissie, active), _)| *commissie && *active)
        .map(|&((id, number, name, ..), _)| {
            let (baten, lasten) = totals(id);
            json!({ "number": number, "name": name, "href": href(id), "baten": baten, "lasten": lasten, "saldo": baten - lasten })
        })
        .collect()
}

/// Picks one subkostenplaats's lines: its name, or `zonder` for the lines without one.
#[laravel::query]
pub struct Drill {
    #[default]
    subkostenplaats: String,
}

/// Shows one kostenplaats: its totals, its subkostenplaatsen and its recent lines, or one subkostenplaats's.
pub async fn show(
    Params(id): Params<u32>,
    Query(drill): Query<Drill>,
    Query(variant): Query<Variant>,
) -> laravel::Result<Page> {
    let Some(&((id, number, name, commissie, active), (budget, ..))) = PLACES.iter().find(|(place, _)| place.0 == id)
    else {
        return Err(laravel::abort(404));
    };
    let subkostenplaatsen = split(&variant, id);
    let filter =
        (!subkostenplaatsen.is_null() && !drill.subkostenplaats.is_empty()).then_some(drill.subkostenplaats.as_str());
    let lines: Vec<Value> = LINES
        .iter()
        .filter(|line| line.0 == id)
        .filter(|line| match filter {
            None => true,
            Some("zonder") => line.1.is_none(),
            Some(name) => line.1 == Some(name),
        })
        .map(|&(_, subkostenplaats, number, date, description, account, cents)| {
            json!({ "number": number, "date": date, "description": description, "account": account, "subkostenplaats": subkostenplaats.map(numbered), "cents": cents })
        })
        .collect();
    let (baten, lasten) = totals(id);
    render(
        "Fixtures/Kostenplaats",
        props! {
            shell => shell(&variant),
            kostenplaats => json!({ "id": id, "number": number, "name": name, "commissie": commissie, "active": active }),
            boekjaar => "2026-2027",
            totals => json!({ "budget": budget, "baten": baten, "lasten": lasten, "saldo": baten - lasten }),
            subkostenplaatsen,
            filter,
            lines,
        },
    )
}
