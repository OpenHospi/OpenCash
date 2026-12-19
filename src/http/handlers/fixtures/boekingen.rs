// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The bookings: the list, the concepts, one entry, the four ways to book, and the page of one account.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{KOSTENPLAATSEN, SUBKOSTENPLAATSEN, Variant, accounts, kostenplaatsen, numbered, shell, writes};

/// The boekjaren of the list's select, the current one first.
const BOEKJAREN: [(u32, &str); 3] = [(3, "2026-2027"), (2, "2025-2026"), (1, "2024-2025")];

/// Searches the descriptions and numbers of the boekjaar (`?zoek=`).
#[laravel::query]
pub struct ListQuery {
    #[default]
    zoek: String,
}

/// Lists the journal entries of a boekjaar, a page at a time; `?state=empty` for a new vereniging,
/// `?role=kascommissie` for a reader who changes nothing.
pub async fn index(Query(list): Query<ListQuery>, Query(variant): Query<Variant>) -> laravel::Result<Page> {
    let empty = variant.state == "empty";
    let all = json!([
        { "id": 26, "number": "2026-0026", "date": "2026-10-05", "description": "Geluidsinstallatie", "kostenplaats": numbered("Algemeen"), "cents": 120000, "correction": false },
        { "id": 25, "number": "2026-0025", "date": "2026-10-03", "description": "Drukwerk almanak", "kostenplaats": numbered("Almanakcommissie"), "cents": 25400, "correction": false },
        { "id": 24, "number": "2026-0024", "date": "2026-10-03", "description": "Tegenboeking drukwerk almanak", "kostenplaats": numbered("Algemeen"), "cents": 24500, "correction": true },
        { "id": 23, "number": "2026-0023", "date": "2026-10-02", "description": "Contributie oktober", "kostenplaats": numbered("Algemeen"), "cents": 312500, "correction": false },
        { "id": 22, "number": "2026-0022", "date": "2026-10-01", "description": "Huur zaal ALV", "kostenplaats": numbered("Algemeen"), "cents": 18000, "correction": false },
        { "id": 21, "number": "2026-0021", "date": "2026-09-30", "description": "Drukwerk almanak", "kostenplaats": numbered("Algemeen"), "cents": 24500, "correction": true },
        { "id": 20, "number": "2026-0020", "date": "2026-09-28", "description": "Bus studiereis Gent", "kostenplaats": numbered("Reiscommissie"), "cents": 145000, "correction": false },
        { "id": 19, "number": "2026-0019", "date": "2026-09-27", "description": "Sponsoring Voorbeeld B.V.", "kostenplaats": numbered("Algemeen"), "cents": 50000, "correction": false },
        { "id": 18, "number": "2026-0018", "date": "2026-09-25", "description": "Boodschappen borrel", "kostenplaats": numbered("Activiteitencommissie"), "cents": 8735, "correction": false },
        { "id": 17, "number": "2026-0017", "date": "2026-09-22", "description": "Kasopname", "kostenplaats": null, "cents": 2000, "correction": false },
        { "id": 16, "number": "2026-0016", "date": "2026-09-20", "description": "Bankkosten september", "kostenplaats": numbered("Algemeen"), "cents": 1295, "correction": false },
    ]);
    let search = list.zoek.to_lowercase();
    let entries: Vec<Value> = if empty {
        Vec::new()
    } else {
        all.as_array()
            .into_iter()
            .flatten()
            .filter(|entry| {
                search.is_empty()
                    || ["description", "number"].iter().any(|field| {
                        entry[*field]
                            .as_str()
                            .is_some_and(|text| text.to_lowercase().contains(&search))
                    })
            })
            .cloned()
            .collect()
    };
    let last = if empty || !search.is_empty() { 1 } else { 3 };
    let total = if empty || !search.is_empty() { entries.len() } else { 25 };
    Ok(inertia::render(
        "Boekingen/Index",
        props! {
            shell => shell(&variant),
            "canBook" => writes(&variant.role),
            beginbalans => empty,
            boekjaren => BOEKJAREN.map(|(id, label)| json!({ "id": id, "label": label })),
            boekjaar => BOEKJAREN[0].0,
            entries,
            search => (!list.zoek.is_empty()).then_some(list.zoek),
            page => json!({ "current": 1, "last": last, "total": total }),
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
            "id": number[5..].parse::<u32>().ok(), "number": number, "boekjaar": BOEKJAREN[0].0,
            "date": date, "description": description, "postedBy": "Sam de Penningmeester", "postedAt": at, "automatic": null, "reason": null,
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
                json!([document(1, "factuur-2026-118.pdf", "papierhandel")]),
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
                json!([document(1, "factuur-2026-118.pdf", "papierhandel")]),
            )
        }
        "2026-0026" => {
            let mut asset = posted(7, "0100", "Inventaris", Some("Algemeen"), 120000, 0);
            asset["asset"] = json!({ "id": null, "date": "2026-10-05", "cost": 120000, "kostenplaats": "Algemeen" });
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

/// Chooses the form (`uit`, `in`, `overboeking` or `memoriaal`), its state (`split`, `verschil`,
/// `closed`), the entry a correction starts from, a concept to go on with, a document to book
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
pub async fn create(
    Query(query): Query<NewQuery>,
    Query(variant): Query<Variant>,
    request: Request,
) -> laravel::Result<Page> {
    if query.state == "closed" {
        let errors: inertia::ValidationErrors = [("date", "boekjaarClosed")].into_iter().collect();
        request.inertia().or_abort(500)?.with_errors(errors);
    }
    let accounts = accounts(4)?;
    let id = |number: &str| {
        accounts
            .iter()
            .find(|account| account["number"] == number)
            .map_or(Value::Null, |account| account["value"].clone())
    };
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
        "verschil" => draft(kind, None, None, None, &split(1050)),
        "closed" => draft(
            kind,
            Some("2026-08-15"),
            Some("Drukwerk almanak"),
            Some("1100"),
            &[Start {
                account: "4300",
                kostenplaats: Some("340"),
                btw: Some("hoog"),
                cents: Some(25400),
                ..LINE
            }],
        ),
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
        json!({ "id": 4, "name": "bon-supermarkt.jpg", "pages": ["/_fixtures/bon/supermarkt"], "file": "/_fixtures/bon/supermarkt" })
    });
    let kostenplaatsen: Vec<Value> = KOSTENPLAATSEN
        .iter()
        .map(|&(number, name)| json!({ "value": number, "number": number, "name": name }))
        .collect();
    let subkostenplaatsen = (variant.subkostenplaatsen != "uit").then(|| {
        let mut map = serde_json::Map::new();
        for &(kostenplaats, number, name) in &SUBKOSTENPLAATSEN {
            let Some(&(parent, _)) = KOSTENPLAATSEN.iter().find(|place| place.1 == kostenplaats) else {
                continue;
            };
            if let Value::Array(list) = map.entry(parent).or_insert_with(|| json!([])) {
                list.push(json!({ "value": number.replace('.', ""), "number": number, "name": name }));
            }
        }
        map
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
            kostenplaatsen,
            subkostenplaatsen,
            btw => query.btw != "nee",
            tarieven => json!({ "hoog": 21, "laag": 9 }),
            budgets => json!({}),
            today => "2026-10-05",
            concept,
            correction,
            document,
            recurring => Value::Null,
            copy,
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

/// Chooses the account (`?nummer=1100`) and whether corrected pairs hide (`?verberg=1`).
#[laravel::query]
pub struct AccountQuery {
    #[default]
    nummer: String,
    #[default]
    verberg: u8,
}

/// Shows the lines of one account in the boekjaar with a running balance, from its beginsaldo to
/// its eindsaldo; the server computes every balance.
pub async fn account(Query(query): Query<AccountQuery>, Query(variant): Query<Variant>) -> laravel::Result<Page> {
    let hide_corrected = query.verberg == 1;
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
    let mut saldo = begin;
    let lines: Vec<Value> = rows
        .into_iter()
        .filter(|row| !hide_corrected || !row.5)
        .map(|(date, number, description, kostenplaats, cents, corrected)| {
            saldo += cents;
            json!({
                "id": number[5..].parse::<u32>().ok(), "number": number, "date": date, "description": description,
                "kostenplaats": kostenplaats.map(numbered), "debit": cents.max(0), "credit": (-cents).max(0),
                "saldo": saldo, "corrected": corrected,
            })
        })
        .collect();
    Ok(inertia::render(
        "Rapporten/Rekening",
        props! {
            shell => shell(&variant),
            account,
            boekjaren => json!({ "list": BOEKJAREN.map(|(id, label)| json!({ "id": id, "label": label })), "shown": BOEKJAREN[0].0 }),
            begin => json!({ "date": "2026-09-01", "saldo": begin }),
            end => json!({ "date": "2026-10-03", "saldo": saldo }),
            lines,
            periods => ["2026-09", "2026-10"],
            kostenplaatsen => kostenplaatsen(),
            filters => json!({ "period": null, "kostenplaats": null, "hideCorrected": hide_corrected }),
        },
    ))
}
