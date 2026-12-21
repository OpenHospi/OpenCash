// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The bookings: the list, the concepts, one entry, the four ways to book, and the page of one account.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{
    KOSTENPLAATSEN, Variant, account_id, accounts, kostenplaats_ids, kostenplaatsen, numbered, shell,
    subkostenplaats_ids, total, writes,
};
use crate::http::handlers::journal_entries::{Correctie, Sort};
use crate::http::handlers::reports::grootboek::LineSort;
use crate::http::table::{self, Dir, Facet, TableQuery};
use crate::models::{BookingKind, KostenplaatsId};

/// The sort and the facets of the list, as the real list reads them.
#[laravel::query]
pub struct ListQuery {
    #[default]
    sort: Sort,
    #[default]
    kostenplaats: Vec<i64>,
    #[default]
    soort: Vec<BookingKind>,
    #[default]
    correctie: Vec<Correctie>,
}

/// The entries of the boekjaar 2026, the highest number first: the newest by hand, the rest made
/// up from a year of borrels, contributie and bank costs.
fn entries() -> Vec<Value> {
    let entry =
        |number: i64, date: String, description: &str, place: &str, cents: i64, kind: &str, correction: bool| {
            let id = KOSTENPLAATSEN
                .iter()
                .find(|row| row.1 == place)
                .and_then(|row| row.0.parse::<i64>().ok());
            json!({
                "id": number, "number": format!("2026-{number:04}"), "date": date, "description": description,
                "kostenplaats": id.map(|_| numbered(place)), "kostenplaatsen": id.into_iter().collect::<Vec<_>>(),
                "cents": cents, "correction": correction, "kind": kind,
            })
        };
    let mut all = vec![
        entry(
            120,
            "2026-10-05".into(),
            "Geluidsinstallatie",
            "Algemeen",
            120_000,
            "uit",
            false,
        ),
        entry(
            119,
            "2026-10-03".into(),
            "Drukwerk almanak",
            "Almanakcommissie",
            25_400,
            "uit",
            false,
        ),
        entry(
            118,
            "2026-10-03".into(),
            "Tegenboeking drukwerk almanak",
            "Algemeen",
            24_500,
            "in",
            true,
        ),
        entry(
            117,
            "2026-10-02".into(),
            "Contributie oktober",
            "Algemeen",
            312_500,
            "in",
            false,
        ),
        entry(
            116,
            "2026-10-01".into(),
            "Huur zaal ALV",
            "Algemeen",
            18_000,
            "uit",
            false,
        ),
        entry(
            115,
            "2026-09-30".into(),
            "Drukwerk almanak",
            "Algemeen",
            24_500,
            "uit",
            true,
        ),
        entry(
            114,
            "2026-09-28".into(),
            "Bus studiereis Gent",
            "Reiscommissie",
            145_000,
            "uit",
            false,
        ),
        entry(
            113,
            "2026-09-27".into(),
            "Sponsoring Voorbeeld B.V.",
            "Algemeen",
            50_000,
            "in",
            false,
        ),
        entry(
            112,
            "2026-09-25".into(),
            "Boodschappen borrel",
            "Activiteitencommissie",
            8_735,
            "uit",
            false,
        ),
        entry(111, "2026-09-22".into(), "Kasopname", "", 2_000, "overboeking", false),
        entry(
            110,
            "2026-09-20".into(),
            "Bankkosten september",
            "Algemeen",
            1_295,
            "uit",
            false,
        ),
        entry(
            109,
            "2026-09-18".into(),
            "Afschrijving geluidsinstallatie",
            "Algemeen",
            2_000,
            "memoriaal",
            false,
        ),
    ];
    let made = [
        ("Inkoop bar", "Bar", 18_450, "uit"),
        ("Opbrengst borrel", "Borrel", 42_300, "in"),
        ("Contributie", "Algemeen", 287_500, "in"),
        ("Bankkosten", "Algemeen", 1_295, "uit"),
        ("Declaratie lunch bestuur", "Bestuur", 6_480, "uit"),
        ("Huur sociëteit", "Huisvesting", 95_000, "uit"),
        ("Overboeking naar spaarrekening", "", 100_000, "overboeking"),
    ];
    for number in (1..=108).rev() {
        let (description, place, cents, kind) = made[usize::try_from(number).unwrap_or(0) % made.len()];
        // Two days apart from early January, the higher number the later date.
        let days = (number - 1) * 2;
        let (month, day) = (1 + days / 28, 1 + days % 28);
        all.push(entry(
            number,
            format!("2026-{month:02}-{day:02}"),
            description,
            place,
            cents + number * 10,
            kind,
            false,
        ));
    }
    all
}

/// Lists the journal entries of a boekjaar, searched, filtered, counted, sorted and paged as the
/// real list does; `?state=empty` for a new vereniging, `?role=kascommissie` for a reader who
/// changes nothing.
pub async fn index(
    Query(variant): Query<Variant>,
    Query(table): Query<TableQuery>,
    Query(list): Query<ListQuery>,
) -> laravel::Result<Page> {
    let empty = variant.state == "empty";
    let wanted = table.search().map(str::to_lowercase);
    let mut options: Vec<i64> = KOSTENPLAATSEN
        .iter()
        .filter_map(|row| row.0.parse::<i64>().ok())
        .collect();
    options.push(0);
    let mut kostenplaats = Facet::new(list.kostenplaats, options);
    let mut soort = Facet::of(list.soort);
    let mut correctie = Facet::of(list.correctie);
    let mut rows = Vec::new();
    for entry in if empty { Vec::new() } else { entries() } {
        let text = |key: &str| entry[key].as_str().unwrap_or_default().to_lowercase();
        if wanted
            .as_deref()
            .is_some_and(|wanted| !text("description").contains(wanted) && !text("number").contains(wanted))
        {
            continue;
        }
        let mut places: Vec<i64> = serde_json::from_value(entry["kostenplaatsen"].clone())?;
        if places.is_empty() {
            places.push(0);
        }
        let kind: BookingKind = serde_json::from_value(entry["kind"].clone())?;
        let correction = [if entry["correction"] == true {
            Correctie::Ja
        } else {
            Correctie::Nee
        }];
        let keeps = [
            kostenplaats.keeps(&places),
            soort.keeps(&[kind]),
            correctie.keeps(&correction),
        ];
        if table::others(&keeps, 0) {
            kostenplaats.count(&places);
        }
        if table::others(&keeps, 1) {
            soort.count(&[kind]);
        }
        if table::others(&keeps, 2) {
            correctie.count(&correction);
        }
        if keeps.iter().all(|keeps| *keeps) {
            rows.push(entry);
        }
    }
    let sorted = table.sorted(list.sort, Dir::Desc);
    let text = |entry: &Value, key: &str| entry[key].as_str().unwrap_or_default().to_lowercase();
    match sorted.column {
        Sort::Nummer => sorted.sort_by(&mut rows, |entry| entry["id"].as_i64()),
        Sort::Datum => sorted.sort_by(&mut rows, |entry| text(entry, "date")),
        Sort::Omschrijving => sorted.sort_by(&mut rows, |entry| text(entry, "description")),
        Sort::Kostenplaats => sorted.sort_by(&mut rows, |entry| entry["kostenplaats"].as_str().map(str::to_owned)),
        Sort::Bedrag => sorted.sort_by(&mut rows, |entry| entry["cents"].as_i64()),
    }
    let facets = serde_json::Map::from_iter([
        ("kostenplaats".to_owned(), kostenplaats.json()),
        ("soort".to_owned(), soort.json()),
        ("correctie".to_owned(), correctie.json()),
    ]);
    let (mut rows, state) = table.page(rows, &sorted, facets)?;
    // The facets read these; the page's rows carry only what the real list sends.
    for row in &mut rows {
        if let Some(row) = row.as_object_mut() {
            row.remove("kostenplaatsen");
            row.remove("kind");
        }
    }
    let labels: serde_json::Map<String, Value> = KOSTENPLAATSEN
        .iter()
        .map(|&(number, name)| (number.to_owned(), json!(numbered(name))))
        .collect();

    Ok(inertia::render(
        "Boekingen/Index",
        props! {
            shell => shell(&variant),
            "canBook" => writes(&variant.role),
            beginbalans => empty,
            kostenplaatsen => labels,
            rows,
            table => state,
        },
    ))
}

/// Lists the author's own concepts: saved forms with no number, posted by nobody yet.
pub async fn concepts(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Boekingen/Concepten",
        props! {
            shell => shell(&variant),
            concepts => json!([
                { "id": 2, "kind": "uit", "saved": "2026-10-04", "date": "2026-10-04", "description": "Taart bestuurswissel", "cents": 3495 },
                { "id": 1, "kind": "memoriaal", "saved": "2026-10-02", "date": "2026-09-30", "description": "Vooruitbetaalde zaalhuur", "cents": null },
            ]),
        },
    ))
}

/// Lists the recurring bookings: a monthly one with its IBAN, a yearly one, and one that ended.
pub async fn recurring(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Boekingen/Terugkerend",
        props! {
            shell => shell(&variant),
            recurring => json!([
                { "id": 3, "kind": "uit", "description": "Huur opslag", "cents": 12500, "interval": "monthly", "next": "2026-11-01", "ends": "2027-06-30", "running": true, "iban": "NL61 TEST 0001 2345 67" },
                { "id": 2, "kind": "memoriaal", "description": "Afschrijving bar", "cents": null, "interval": "yearly", "next": "2027-08-31", "ends": null, "running": true, "iban": null },
                { "id": 1, "kind": "in", "description": "Sponsoring drukkerij", "cents": 50000, "interval": "quarterly", "next": "2026-10-01", "ends": "2026-09-30", "running": false, "iban": null },
            ]),
        },
    ))
}

/// One line of a posted entry: the account, its kostenplaats, debit and credit.
fn posted(id: u32, number: &str, name: &str, kostenplaats: Option<&str>, debit: i64, credit: i64) -> Value {
    json!({
        "id": id, "account": number.parse::<u32>().ok(), "number": number, "name": name,
        "kostenplaats": kostenplaats.map(numbered),
        "subkostenplaats": null, "debit": debit, "credit": credit, "asset": null,
    })
}

/// Another entry this one is tied to, by its id and its number.
fn linked(number: &str) -> Value {
    json!({ "id": number[5..].parse::<u32>().ok(), "number": number })
}

/// A document of an entry, drawn by the synthetic receipt `receipt`.
fn document(id: u32, name: &str, receipt: &str) -> Value {
    let src = format!("/_fixtures/bon/{receipt}");
    json!({ "id": id, "name": name, "pages": [src], "file": src, "filePages": 1, "counterparty": true })
}

/// Shows one posted entry as a page: who posted it and when, its lines, its documents, and the
/// link to its correction or its original; `?role=kascommissie` reads it and changes nothing.
pub async fn show(Params(number): Params<String>, Query(variant): Query<Variant>) -> laravel::Result<Page> {
    let entry = |number: &str, date: &str, description: &str, at: &str, total: i64| {
        json!({
            "id": number[5..].parse::<u32>().ok(), "number": number, "boekjaar": 3,
            "date": date, "description": description, "postedBy": "Sam de Penningmeester", "postedAt": at, "automatic": null, "via": null, "reason": null,
            "reverses": null, "reversedBy": null, "corrects": null, "correctedBy": null, "total": total,
        })
    };
    let (mut entry, lines, documents) = match number.as_str() {
        "2026-0021" => {
            let mut entry = entry(
                "2026-0021",
                "2026-09-30",
                "Drukwerk almanak",
                "2026-09-30T14:12:00Z",
                24500,
            );
            entry["reason"] = json!("Verkeerde kostenplaats en bedrag.");
            entry["reversedBy"] = linked("2026-0024");
            entry["correctedBy"] = linked("2026-0025");
            (
                entry,
                json!([
                    posted(1, "4300", "Drukwerk", Some("Algemeen"), 24500, 0),
                    posted(2, "1100", "Bank", None, 0, 24500)
                ]),
                json!([document(1, "factuur-2026-118.pdf", "drukkerij")]),
            )
        }
        "2026-0024" => {
            let mut entry = entry(
                "2026-0024",
                "2026-10-03",
                "Tegenboeking drukwerk almanak",
                "2026-10-03T09:40:00Z",
                24500,
            );
            entry["reason"] = json!("Verkeerde kostenplaats en bedrag.");
            entry["reverses"] = linked("2026-0021");
            (
                entry,
                json!([
                    posted(3, "4300", "Drukwerk", Some("Algemeen"), 0, 24500),
                    posted(4, "1100", "Bank", None, 24500, 0)
                ]),
                json!([]),
            )
        }
        "2026-0025" => {
            let mut entry = entry(
                "2026-0025",
                "2026-10-03",
                "Drukwerk almanak",
                "2026-10-03T09:40:00Z",
                25400,
            );
            entry["reason"] = json!("Verkeerde kostenplaats en bedrag.");
            entry["corrects"] = linked("2026-0021");
            (
                entry,
                json!([
                    posted(5, "4300", "Drukwerk", Some("Almanakcommissie"), 25400, 0),
                    posted(6, "1100", "Bank", None, 0, 25400)
                ]),
                json!([document(1, "factuur-2026-118.pdf", "drukkerij")]),
            )
        }
        "2026-0026" => {
            let mut asset = posted(7, "0100", "Inventaris", Some("Algemeen"), 120000, 0);
            asset["asset"] = json!({ "id": null, "date": "2026-10-05", "cost": 120000, "kostenplaats": null, "name": "Geluidsinstallatie", "plichtig": true, "btw": 25200 });
            (
                entry(
                    "2026-0026",
                    "2026-10-05",
                    "Geluidsinstallatie",
                    "2026-10-05T11:20:00Z",
                    120000,
                ),
                json!([asset, posted(8, "1100", "Bank", None, 0, 120000)]),
                json!([document(2, "factuur-2026-131.pdf", "papierhandel")]),
            )
        }
        "2026-0023" => (
            entry(
                "2026-0023",
                "2026-10-02",
                "Contributie oktober",
                "2026-10-02T06:00:00Z",
                312500,
            ),
            json!([
                posted(9, "1100", "Bank", None, 312500, 0),
                posted(10, "1200", "Debiteuren", None, 0, 312500)
            ]),
            json!([]),
        ),
        _ => return Err(laravel::abort(404)),
    };
    entry["lines"] = lines;
    let books = writes(&variant.role);
    let answered = ["reverses", "reversedBy", "correctedBy"]
        .iter()
        .any(|link| !entry[*link].is_null());
    Ok(inertia::render(
        "Boekingen/Show",
        props! {
            shell => shell(&variant),
            canCorrect => books && !answered,
            canCopy => books,
            canAddDocument => books,
            canRedact => books,
            redacted => json!([]),
            entry,
            documents,
            unlinked => if books { json!([{ "value": "4", "label": "bon-supermarkt.jpg" }]) } else { json!([]) },
            kostenplaatsen => if books { kostenplaatsen() } else { json!([]) },
            assetLife => 5,
        },
    ))
}

/// Chooses the form (`uit`, `in`, `overboeking` or `memoriaal`), its state (`split`, `drie` or `verschil`),
/// the entry a correction starts from, a concept to go on with, a document to book
/// from, and whether the vereniging is btw-plichtig (`?btw=nee`).
#[laravel::query]
pub struct NewQuery {
    #[default]
    soort: String,
    #[default]
    state: String,
    #[default]
    correctie: String,
    #[default]
    concept: String,
    #[default]
    document: String,
    #[default]
    btw: String,
}

/// A line of a form to start from: the account by number, the kostenplaats and subkostenplaats by
/// number, the amount with its btw tariff, or a debit and a credit.
struct Start<'a> {
    account: &'a str,
    kostenplaats: Option<&'a str>,
    subkostenplaats: Option<&'a str>,
    btw: Option<&'a str>,
    cents: Option<i64>,
    debit: Option<i64>,
    credit: Option<i64>,
}

const LINE: Start = Start {
    account: "",
    kostenplaats: None,
    subkostenplaats: None,
    btw: None,
    cents: None,
    debit: None,
    credit: None,
};

/// Shows the form for a new booking: money out, money in, a transfer between own accounts, or a
/// memoriaal of debet and credit lines. The ids of the kostenplaatsen are their numbers, and those
/// of the subkostenplaatsen their numbers without the dot.
pub async fn create(Query(query): Query<NewQuery>, Query(variant): Query<Variant>) -> laravel::Result<Page> {
    let accounts = accounts(4)?;
    let id = |number: &str| account_id(&accounts, number);
    let draft = |kind: &str, date: Option<&str>, description: Option<&str>, from: Option<&str>, lines: &[Start]| {
        json!({
            "kind": kind, "date": date, "description": description, "from": from.map(id), "to": null, "cents": null,
            "lines": lines.iter().map(|line| json!({
                "account": if line.account.is_empty() { Value::Null } else { id(line.account) },
                "kostenplaats": line.kostenplaats.and_then(|number| number.parse::<u32>().ok()),
                "subkostenplaats": line.subkostenplaats.and_then(|number| number.replace('.', "").parse::<u32>().ok()),
                "cents": line.cents, "btw": line.btw, "btw_cents": null, "debit": line.debit, "credit": line.credit,
            })).collect::<Vec<_>>(),
        })
    };
    let split = |second: i64| {
        [
            Start {
                account: "4010",
                kostenplaats: Some("310"),
                subkostenplaats: Some("310.01"),
                btw: Some("laag"),
                cents: Some(2245),
                ..LINE
            },
            Start {
                account: "4040",
                kostenplaats: Some("310"),
                subkostenplaats: Some("310.01"),
                btw: Some("hoog"),
                cents: Some(second),
                ..LINE
            },
        ]
    };
    let kind = match query.soort.as_str() {
        "in" | "overboeking" | "memoriaal" => query.soort.as_str(),
        _ => "uit",
    };
    let copy = match query.state.as_str() {
        "split" if kind == "uit" => draft(kind, None, None, None, &split(1250)),
        "drie" if kind == "uit" => draft(
            kind,
            None,
            None,
            None,
            &[
                Start {
                    account: "4010",
                    kostenplaats: Some("310"),
                    subkostenplaats: Some("310.01"),
                    btw: Some("laag"),
                    cents: Some(1500),
                    ..LINE
                },
                Start {
                    account: "4040",
                    kostenplaats: Some("100"),
                    btw: Some("hoog"),
                    cents: Some(1250),
                    ..LINE
                },
                Start {
                    account: "4300",
                    kostenplaats: Some("210"),
                    btw: Some("hoog"),
                    cents: Some(745),
                    ..LINE
                },
            ],
        ),
        "verschil" => draft(kind, None, None, None, &split(1050)),
        _ if kind != "uit" => draft(kind, None, None, None, &[]),
        _ => Value::Null,
    };
    let correction = (query.correctie == "2026-0021").then(|| {
        json!({
            "id": 21,
            "number": "2026-0021",
            "form": draft("memoriaal", Some("2026-09-30"), Some("Drukwerk almanak"), None, &[
                Start { account: "4300", kostenplaats: Some("100"), debit: Some(24500), credit: Some(0), ..LINE },
                Start { account: "1100", debit: Some(0), credit: Some(24500), ..LINE },
            ]),
        })
    });
    let concept = match query.concept.as_str() {
        "c1" => {
            json!({ "id": 1, "form": draft("memoriaal", Some("2026-09-30"), Some("Vooruitbetaalde zaalhuur"), None, &[
            Start { account: "1240", debit: Some(60000), credit: Some(0), ..LINE },
            Start { account: "4200", kostenplaats: Some("100"), debit: Some(0), credit: Some(60000), ..LINE },
        ]) })
        }
        "c2" => {
            json!({ "id": 2, "form": draft("uit", Some("2026-10-04"), Some("Taart bestuurswissel"), Some("1000"), &[
            Start { account: "4010", kostenplaats: Some("100"), btw: Some("laag"), cents: Some(3495), ..LINE },
        ]) })
        }
        _ => Value::Null,
    };
    let document = (query.document == "d1").then(|| {
        json!({
            "id": 4, "name": "bon-supermarkt.jpg", "pages": ["/_fixtures/bon/supermarkt"],
            "file": "/_fixtures/bon/supermarkt", "date": "2026-10-04", "cents": 3495,
        })
    });
    Ok(inertia::render(
        "Boekingen/Create",
        props! {
            shell => shell(&variant),
            moneyAccounts => ["1100", "1000"].map(|number| {
                let account = accounts.iter().find(|account| account["number"] == number);
                json!({ "value": id(number), "number": number, "name": account.map(|account| account["name"].clone()) })
            }),
            accounts,
            kostenplaatsen => kostenplaats_ids(),
            subkostenplaatsen => subkostenplaats_ids(&variant),
            btw => query.btw != "nee",
            tarieven => json!({ "hoog": 21, "laag": 9 }),
            budgets => json!({}),
            relaties => [("1", "Drukkerij De Letter"), ("2", "Sponsor Fietsenmaker")]
                .map(|(value, name)| json!({ "value": value, "number": "", "name": name })),
            lastRelaties => json!({}),
            date => "2026-10-05",
            concept,
            correction,
            document,
            recurring => Value::Null,
            copy,
            canRepeat => writes(&variant.role),
            assetSettings => json!({ "activeringsgrens": 45000, "afschrijvingstermijn": 5 }),
        },
    ))
}

/// A line of an account: date, entry, description, kostenplaats, cents into the account, and
/// whether a correction pairs it.
type Line = (
    &'static str,
    &'static str,
    &'static str,
    Option<&'static str>,
    i64,
    bool,
);

/// Chooses the account (`?nummer=1100`), and filters and pages its lines as the real page does.
#[laravel::query]
pub struct FixtureAccountQuery {
    #[default]
    nummer: String,
    #[default]
    kostenplaats: Vec<KostenplaatsId>,
    #[default]
    correctie: Vec<Correctie>,
}

/// Shows the lines of one account in the boekjaar with a running balance, filtered, searched and
/// A line of the account fixture: date, entry, description, kostenplaats, cents and corrected.
type AccountLine<'a> = (String, String, String, Option<&'a str>, i64, bool);

/// paged as the real page does; the Bank has 60 contributie lines more, so it pages.
pub async fn account(
    Query(query): Query<FixtureAccountQuery>,
    Query(table): Query<TableQuery>,
    Query(variant): Query<Variant>,
) -> laravel::Result<Page> {
    let (account, begin, rows): (Value, i64, Vec<Line>) = match query.nummer.as_str() {
        "4300" => (
            json!({ "id": 4300, "number": "4300", "name": "Drukwerk", "kind": "lasten" }),
            0,
            vec![
                (
                    "2026-09-14",
                    "2026-0008",
                    "Posters introductie",
                    Some("Algemeen"),
                    6050,
                    false,
                ),
                (
                    "2026-09-30",
                    "2026-0021",
                    "Drukwerk almanak",
                    Some("Algemeen"),
                    24500,
                    true,
                ),
                (
                    "2026-10-03",
                    "2026-0024",
                    "Tegenboeking drukwerk almanak",
                    Some("Algemeen"),
                    -24500,
                    true,
                ),
                (
                    "2026-10-03",
                    "2026-0025",
                    "Drukwerk almanak",
                    Some("Almanakcommissie"),
                    25400,
                    false,
                ),
            ],
        ),
        _ => (
            json!({ "id": 1100, "number": "1100", "name": "Bank", "kind": "bezitting" }),
            1000000,
            vec![
                ("2026-09-14", "2026-0008", "Posters introductie", None, -6050, false),
                ("2026-09-18", "2026-0015", "Inschrijving studiereis", None, 87500, false),
                ("2026-09-20", "2026-0016", "Bankkosten september", None, -1295, false),
                (
                    "2026-09-27",
                    "2026-0019",
                    "Sponsoring Voorbeeld B.V.",
                    None,
                    50000,
                    false,
                ),
                ("2026-09-30", "2026-0021", "Drukwerk almanak", None, -24500, true),
                ("2026-10-02", "2026-0023", "Contributie oktober", None, 312500, false),
                (
                    "2026-10-03",
                    "2026-0024",
                    "Tegenboeking drukwerk almanak",
                    None,
                    24500,
                    true,
                ),
                ("2026-10-03", "2026-0025", "Drukwerk almanak", None, -25400, false),
            ],
        ),
    };
    let mut rows: Vec<AccountLine<'_>> = rows
        .into_iter()
        .map(|(date, entry, description, place, cents, corrected)| {
            (
                date.to_owned(),
                entry.to_owned(),
                description.to_owned(),
                place,
                cents,
                corrected,
            )
        })
        .collect();
    if account["number"] == "1100" {
        for n in 1..=60_u32 {
            let day = 4 + n / 3;
            rows.push((
                format!("2026-{:02}-{:02}", 10 + day / 31, 1 + day % 31),
                format!("2026-{:04}", 25 + n),
                format!("Contributie lid {n:03}"),
                None,
                4_500,
                false,
            ));
        }
    }
    let number = |name: &str| {
        KOSTENPLAATSEN
            .iter()
            .find(|place| place.1 == name)
            .and_then(|place| place.0.parse::<i64>().ok())
            .map_or(KostenplaatsId::from(0), KostenplaatsId::from)
    };
    let mut options: Vec<KostenplaatsId> = KOSTENPLAATSEN
        .iter()
        .filter_map(|place| place.0.parse::<i64>().ok())
        .map(KostenplaatsId::from)
        .collect();
    options.push(KostenplaatsId::from(0));
    let mut kostenplaats = Facet::new(query.kostenplaats, options);
    let mut correctie = Facet::of(query.correctie);
    let wanted = table.search().map(str::to_lowercase);
    let (mut saldo, mut kept, mut lines) = (begin, 0_usize, Vec::new());
    for (date, entry, description, place, cents, corrected) in rows {
        let places = [place.map_or(KostenplaatsId::from(0), number)];
        let state = [if corrected { Correctie::Ja } else { Correctie::Nee }];
        let keeps = [kostenplaats.keeps(&places), correctie.keeps(&state)];
        if table::others(&keeps, 0) {
            kostenplaats.count(&places);
        }
        if table::others(&keeps, 1) {
            correctie.count(&state);
        }
        if !keeps.iter().all(|keeps| *keeps) {
            continue;
        }
        saldo = total([saldo, cents])?;
        kept += 1;
        if wanted
            .as_deref()
            .is_some_and(|wanted| !description.to_lowercase().contains(wanted) && !entry.contains(wanted))
        {
            continue;
        }
        lines.push((
            kept - 1,
            cents,
            json!({
                "id": entry[5..].parse::<u32>().ok(), "number": entry, "date": date, "description": description,
                "kostenplaats": place.map(numbered), "debit": cents.max(0), "credit": (-cents).max(0),
                "saldo": saldo, "corrected": corrected,
            }),
        ));
    }
    let sorted = table.sorted(LineSort::Datum, Dir::Asc);
    if sorted.dir == Dir::Desc {
        lines.reverse();
    }
    let facets = serde_json::Map::from_iter([
        ("kostenplaats".to_owned(), kostenplaats.json()),
        ("correctie".to_owned(), correctie.json()),
    ]);
    let (lines, state) = table.page(lines, &sorted, facets)?;
    let earliest = lines.iter().min_by_key(|line| line.0);
    let latest = lines.iter().max_by_key(|line| line.0);
    let first = earliest.is_none_or(|line| line.0 == 0);
    let last = latest.is_none_or(|line| line.0 + 1 == kept);
    let before = earliest.map_or(Ok(begin), |line| {
        total([line.2["saldo"].as_i64().unwrap_or_default(), -line.1])
    })?;
    let edge = |line: Option<&(usize, i64, Value)>, fallback: &str| {
        line.map_or_else(|| json!(fallback), |line| line.2["date"].clone())
    };
    let begin = json!({
        "date": if first { json!("2026-09-01") } else { edge(earliest, "2026-09-01") },
        "saldo": before, "first": first,
    });
    let end = json!({
        "date": if last { json!("2027-08-31") } else { edge(latest, "2027-08-31") },
        "saldo": latest.map_or(saldo, |line| line.2["saldo"].as_i64().unwrap_or_default()),
        "last": last,
    });
    let rows: Vec<Value> = lines.into_iter().map(|line| line.2).collect();
    let options: Vec<Value> = KOSTENPLAATSEN
        .iter()
        .map(|&(number, name)| json!({ "value": number.trim_start_matches('0'), "number": number, "name": name }))
        .collect();
    Ok(inertia::render(
        "Rapporten/Rekening",
        props! {
            shell => shell(&variant),
            account,
            begin,
            end,
            rows,
            table => state,
            range => json!({ "van": null, "tot": null }),
            kostenplaatsen => options,
        },
    ))
}
