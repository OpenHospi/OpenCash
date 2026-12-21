// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The kostenplaatsen with their figures, subkostenplaatsen and lines, for the report, the Overzicht
//! and each kostenplaats's own page (docs/ARCHITECTURE.md 4.5).

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{SUBKOSTENPLAATSEN, Variant, minus, numbered, shell, total};
use crate::http::handlers::reports::kostenplaatsen::{LineSort, ShowQuery};
use crate::http::table::{self, Dir, Facet, TableQuery};
use crate::models::{AccountId, BudgetWarning, SubkostenplaatsId};

/// A kostenplaats: id, number, name, whether it is a commissie and whether it is active.
type Place = (u32, &'static str, &'static str, bool, bool);

/// Its begrote baten and lasten in the Begroting and in the Herbegroting of the H-ALV, in cents.
type Figures = (i64, i64, i64, i64);

/// The kostenplaatsen in number order; the inactive Lustrumcommissie has no budget this year.
const PLACES: [(Place, Figures); 9] = [
    (
        (1, "100", "Algemeen", false, true),
        (1500000, 1580000, 1450000, 1630000),
    ),
    ((9, "110", "Bestuur", false, true), (0, 120000, 0, 120000)),
    ((5, "210", "Borrel", false, true), (20000, 40000, 24000, 56000)),
    ((6, "220", "Bar", false, true), (60000, 50000, 60000, 50000)),
    (
        (3, "310", "Activiteitencommissie", true, true),
        (90000, 160000, 90000, 180000),
    ),
    (
        (4, "320", "Reiscommissie", true, true),
        (250000, 300000, 250000, 300000),
    ),
    ((7, "330", "Lustrumcommissie", true, false), (0, 0, 0, 0)),
    (
        (2, "340", "Almanakcommissie", true, true),
        (20000, 130000, 20000, 120000),
    ),
    ((8, "410", "Huisvesting", false, true), (0, 240000, 0, 240000)),
];

/// Onvoorzien: begrote lasten without a kostenplaats, in the Begroting and the Herbegroting.
const ONVOORZIEN: (i64, i64) = (50000, 30000);

/// The budget versions of the boekjaar: key, name and the date the ALV decided it; the last is current.
pub(super) const VERSIONS: [(&str, &str, &str); 2] = [
    ("begroting", "Begroting", "2026-06-10"),
    ("herbegroting", "Herbegroting", "2027-02-11"),
];

/// The kostenplaatsen of the settings: number, name, whether it is the fixed Algemeen, active, a
/// commissie, and used by booking lines.
pub(super) fn places() -> Vec<Value> {
    PLACES
        .iter()
        .map(|&((id, number, name, commissie, active), _)| {
            let used = SPLIT.iter().any(|split| split.0 == id);
            json!({ "id": id, "number": number, "name": name, "fixed": id == 1, "active": active, "commissie": commissie, "used": used })
        })
        .collect()
}

/// The kostenplaatsen with the begrote baten, lasten and saldo of one budget version, and its
/// Onvoorzien.
pub(super) fn budget_rows(version: &str) -> laravel::Result<(Vec<Value>, i64)> {
    let herbegroting = version == "herbegroting";
    let rows = PLACES
        .iter()
        .map(|&((id, number, name, _, active), figures)| {
            let (baten, lasten) = if herbegroting { (figures.2, figures.3) } else { (figures.0, figures.1) };
            Ok(json!({ "id": id, "number": number, "name": name, "active": active, "baten": baten, "lasten": lasten, "saldo": minus(baten, lasten)? }))
        })
        .collect::<laravel::Result<_>>()?;
    Ok((rows, if herbegroting { ONVOORZIEN.1 } else { ONVOORZIEN.0 }))
}

/// The next free kostenplaats number in the hundred that starts at `from`: the first free ten, else
/// the first free number; none when the hundred is full.
// NOTE: no specification governs this: our own design, so the user never has to pick a number.
fn next_free(from: u32) -> Option<u32> {
    let taken = |number: u32| PLACES.iter().any(|(place, _)| place.1.parse() == Ok(number));
    (from + 10..from + 100)
        .step_by(10)
        .chain(from + 1..from + 100)
        .find(|&number| !taken(number))
}

/// Every range of a hundred with its group name, if any, and the number a new kostenplaats in it
/// gets, and the next free ten after the highest number for a vereniging without groups.
pub(super) fn numbering() -> (Vec<Value>, u32) {
    let groups = (1..=9_u32)
        .map(|hundred| {
            let from = (hundred * 100).to_string();
            let name = GROUPS.iter().find(|group| group.0 == from).map(|group| group.1);
            let next = next_free(hundred * 100).map(|number| format!("{number:03}"));
            json!({ "from": from, "name": name, "next": next })
        })
        .collect();
    let highest = PLACES
        .iter()
        .filter_map(|(place, _)| place.1.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    (groups, (highest / 10 + 1) * 10)
}

/// The groups of kostenplaatsen, one name per range of a hundred.
pub(super) const GROUPS: [(&str, &str); 5] = [
    ("100", "Algemeen"),
    ("200", "Overige activiteiten"),
    ("300", "Commissies"),
    ("400", "Vaste lasten"),
    ("900", "Buitengewoon"),
];

/// Kostenplaats, subkostenplaats (none: zonder subkostenplaats), baten and lasten, in cents.
const SPLIT: [(u32, Option<&str>, i64, i64); 13] = [
    (1, None, 1250000, 1377350),
    (9, None, 0, 85000),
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
    (8, None, 0, 60000),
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
fn totals(id: u32) -> laravel::Result<(i64, i64)> {
    let rows = || SPLIT.iter().filter(move |row| row.0 == id);
    Ok((total(rows().map(|row| row.2))?, total(rows().map(|row| row.3))?))
}

/// The subkostenplaatsen of a kostenplaats with their figures and "Zonder subkostenplaats" last, or null
/// when the vereniging has them off or the kostenplaats has none.
fn split(variant: &Variant, id: u32) -> laravel::Result<Value> {
    let rows: Vec<_> = SPLIT
        .iter()
        .filter(|row| row.0 == id && (row.2, row.3) != (0, 0))
        .collect();
    if variant.subkostenplaatsen == "uit" || rows.iter().all(|row| row.1.is_none()) {
        return Ok(Value::Null);
    }
    rows.iter()
        .map(|&&(_, name, baten, lasten)| -> laravel::Result<Value> {
            let query = name.map_or(0, sub_id);
            let number = name.and_then(|name| SUBKOSTENPLAATSEN.iter().find(|sub| sub.2 == name)).map(|sub| sub.1);
            Ok(json!({ "number": number, "name": name, "baten": baten, "lasten": lasten, "saldo": minus(baten, lasten)?, "href": format!("{}?subkostenplaats[]={query}", href(id)) }))
        })
        .collect()
}

/// The two budget amounts of one version.
fn budget(baten: i64, lasten: i64) -> Value {
    json!({ "baten": baten, "lasten": lasten })
}

/// One row of the budget report: the budgets of the versions shown, the realisatie and the
/// difference of the realised saldo with the last budget shown; the warning on its lasten at 80%.
fn budget_row(versions: &[&str], figures: Figures, baten: i64, lasten: i64) -> laravel::Result<Value> {
    let pick = |version: &str| {
        if version == "herbegroting" {
            (figures.2, figures.3)
        } else {
            (figures.0, figures.1)
        }
    };
    let budgets: serde_json::Map<String, Value> = versions
        .iter()
        .map(|&version| {
            let (b, l) = pick(version);
            (version.to_owned(), budget(b, l))
        })
        .collect();
    let (b, l) = pick(versions.last().copied().unwrap_or("begroting"));
    let saldo = minus(baten, lasten)?;
    let verschil = minus(saldo, minus(b, l)?)?;
    let warning = BudgetWarning::of(l, lasten, 80);
    Ok(
        json!({ "budgets": budgets, "baten": baten, "lasten": lasten, "saldo": saldo, "verschil": verschil, "warning": warning }),
    )
}

/// The budget report of the boekjaar: per kostenplaats the begrote and realised baten and lasten and
/// the difference, grouped per hundred, the total on top and the reserveringen below
/// (docs/ARCHITECTURE.md 4.5). `version` is `begroting`, `herbegroting`, or `vergelijken` for both.
pub fn report(variant: &Variant, version: &str) -> laravel::Result<Value> {
    let versions: &[&str] = match version {
        "herbegroting" => &["herbegroting"],
        "vergelijken" => &["begroting", "herbegroting"],
        _ => &["begroting"],
    };
    let mut sum: Figures = (0, 0, 0, 0);
    let (mut baten, mut lasten) = (0, 0);
    let rows: Vec<Value> = PLACES
        .iter()
        .map(|&((id, number, name, _, active), figures)| -> laravel::Result<Value> {
            let (b, l) = totals(id)?;
            sum = (
                total([sum.0, figures.0])?,
                total([sum.1, figures.1])?,
                total([sum.2, figures.2])?,
                total([sum.3, figures.3])?,
            );
            (baten, lasten) = (total([baten, b])?, total([lasten, l])?);
            let group = GROUPS.iter().find(|(from, _)| from[..1] == number[..1]);
            let mut row = budget_row(versions, figures, b, l)?;
            row["group"] = json!(group.map(|&(from, name)| format!("{from} {name}")));
            row["number"] = json!(number);
            row["kostenplaats"] = json!(name);
            row["active"] = json!(active);
            row["href"] = json!(href(id));
            row["subkostenplaatsen"] = split(variant, id)?;
            Ok(row)
        })
        .collect::<laravel::Result<_>>()?;
    let onvoorzien = (0, ONVOORZIEN.0, 0, ONVOORZIEN.1);
    sum = (
        sum.0,
        total([sum.1, onvoorzien.1])?,
        sum.2,
        total([sum.3, onvoorzien.3])?,
    );
    let mut totals = budget_row(versions, sum, baten, lasten)?;
    totals["warning"] = Value::Null;
    let names = |key: &str| {
        if key == "herbegroting" {
            "Herbegroting (H-ALV)"
        } else {
            "Begroting"
        }
    };
    Ok(json!({
        "version": if versions.len() > 1 { "vergelijken" } else { versions[0] },
        "versions": VERSIONS.map(|(key, _, adopted)| json!({ "key": key, "name": names(key), "adoptedOn": adopted })),
        "shown": versions,
        "total": totals,
        "rows": rows,
        "onvoorzien": budget_row(versions, onvoorzien, 0, 0)?,
        "reserveringen": [
            { "kind": "toevoeging", "reserve": "Bestemmingsreserve lustrum", "budgets": versions.iter().map(|&key| (key.to_owned(), json!(150000))).collect::<serde_json::Map<_, _>>(), "booked": 0 },
        ],
    }))
}

/// The active commissies among the kostenplaatsen, for their cards on the Overzicht.
pub fn commissies() -> laravel::Result<Value> {
    PLACES
        .iter()
        .filter(|((.., commissie, active), _)| *commissie && *active)
        .map(|&((id, number, name, ..), _)| {
            let (baten, lasten) = totals(id)?;
            Ok(json!({ "id": id, "number": number, "name": name, "href": href(id), "baten": baten, "lasten": lasten, "saldo": minus(baten, lasten)? }))
        })
        .collect()
}

/// The id the fixtures give a subkostenplaats: its place in the list, from 1.
fn sub_id(name: &str) -> i64 {
    SUBKOSTENPLAATSEN
        .iter()
        .position(|sub| sub.2 == name)
        .and_then(|at| i64::try_from(at + 1).ok())
        .unwrap_or_default()
}

/// Shows one kostenplaats: its totals, its subkostenplaatsen and its lines, filtered, searched,
/// sorted and paged as the real page does.
pub async fn show(
    Params(id): Params<u32>,
    Query(table): Query<TableQuery>,
    Query(query): Query<ShowQuery>,
    Query(variant): Query<Variant>,
) -> laravel::Result<Page> {
    let Some(&((id, number, name, commissie, active), figures)) = PLACES.iter().find(|(place, _)| place.0 == id) else {
        return Err(laravel::abort(404));
    };
    let split = split(&variant, id)?;
    let lines: Vec<_> = LINES.iter().filter(|line| line.0 == id).collect();
    let mut accounts: Vec<&str> = lines.iter().map(|line| line.5).collect();
    accounts.sort_unstable();
    accounts.dedup();
    let account_id = |label: &str| {
        let at = accounts
            .iter()
            .position(|account| *account == label)
            .unwrap_or_default();
        AccountId::from(i64::try_from(at).unwrap_or_default() + 1)
    };
    let mut rekening = Facet::new(query.rekening, accounts.iter().map(|label| account_id(label)).collect());
    let mut options: Vec<SubkostenplaatsId> = SUBKOSTENPLAATSEN
        .iter()
        .filter(|sub| lines.iter().any(|line| line.1 == Some(sub.2)))
        .map(|sub| SubkostenplaatsId::from(sub_id(sub.2)))
        .collect();
    options.push(SubkostenplaatsId::from(0));
    let mut subkostenplaats = Facet::new(query.subkostenplaats, options);
    let wanted = table.search().map(str::to_lowercase);
    let mut rows = Vec::new();
    for &&(_, sub, number, date, description, account, cents) in &lines {
        if wanted
            .as_deref()
            .is_some_and(|wanted| !description.to_lowercase().contains(wanted) && !number.contains(wanted))
        {
            continue;
        }
        let subs = [SubkostenplaatsId::from(sub.map_or(0, sub_id))];
        let accounts = [account_id(account)];
        let keeps = [subkostenplaats.keeps(&subs), rekening.keeps(&accounts)];
        if table::others(&keeps, 0) {
            subkostenplaats.count(&subs);
        }
        if table::others(&keeps, 1) {
            rekening.count(&accounts);
        }
        if keeps.iter().all(|keeps| *keeps) {
            rows.push(json!({
                "id": number[5..].parse::<u32>().ok(), "number": number, "date": date, "description": description,
                "account": account, "subkostenplaats": sub.map(numbered), "cents": cents,
            }));
        }
    }
    let sorted = table.sorted(query.sort, Dir::Desc);
    let text = |row: &Value, key: &str| row[key].as_str().unwrap_or_default().to_lowercase();
    match sorted.column {
        LineSort::Datum => sorted.sort_by(&mut rows, |row| text(row, "date")),
        LineSort::Omschrijving => sorted.sort_by(&mut rows, |row| text(row, "description")),
        LineSort::Rekening => sorted.sort_by(&mut rows, |row| text(row, "account")),
        LineSort::Bedrag => sorted.sort_by(&mut rows, |row| row["cents"].as_i64()),
    }
    let mut facets = serde_json::Map::from_iter([("rekening".to_owned(), rekening.json())]);
    if !split.is_null() {
        facets.insert("subkostenplaats".to_owned(), subkostenplaats.json());
    }
    let (rows, state) = table.page(rows, &sorted, facets)?;
    let subkostenplaatsen: Vec<Value> = SUBKOSTENPLAATSEN
        .iter()
        .filter(|sub| sub.0 == name)
        .map(|sub| json!({ "value": sub_id(sub.2).to_string(), "label": format!("{} {}", sub.1, sub.2) }))
        .collect();
    let accounts: Vec<Value> = accounts
        .iter()
        .map(|label| json!({ "value": account_id(label).to_string(), "label": label }))
        .collect();
    let (baten, lasten) = totals(id)?;
    let current = budget_row(&["herbegroting"], figures, baten, lasten)?;
    Ok(inertia::render(
        "Rapporten/Kostenplaats",
        props! {
            shell => shell(&variant),
            kostenplaats => json!({ "id": id, "number": number, "name": name, "commissie": commissie, "active": active }),
            totals => json!({ "baten": baten, "lasten": lasten, "saldo": minus(baten, lasten)? }),
            budget => json!({ "saldo": minus(figures.2, figures.3)?, "left": current["verschil"], "warning": current["warning"] }),
            split,
            subkostenplaatsen,
            accounts,
            rows,
            table => state,
        },
    ))
}
