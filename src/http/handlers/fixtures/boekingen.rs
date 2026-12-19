// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The bookings: the list, the concepts, one entry, the four ways to book, and the page of one account.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{Variant, accounts, kostenplaatsen, numbered, shell, subkostenplaatsen, writes};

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
fn posted(number: &str, name: &str, kostenplaats: Option<&str>, debit: i64, credit: i64) -> Value {
    json!({ "number": number, "name": name, "kostenplaats": kostenplaats.map(numbered), "debit": debit, "credit": credit })
}

/// Shows one posted entry as a page: who posted it and when, its lines, its document, and the
/// link to its correction or its original.
pub async fn show(Params(number): Params<String>, Query(variant): Query<Variant>) -> laravel::Result<Page> {
    let entry = match number.as_str() {
        "2026-0021" => json!({
            "total": 24500, "number": "2026-0021", "date": "2026-09-30", "description": "Drukwerk almanak",
            "postedBy": "Sam de Penningmeester", "postedAt": "2026-09-30T14:12:00Z",
            "lines": [posted("4300", "Drukwerk", Some("Algemeen"), 24500, 0), posted("1100", "Bank", None, 0, 24500)],
            "document": "factuur-2026-118.pdf", "correctedBy": "2026-0025", "reversedBy": "2026-0024",
        }),
        "2026-0024" => json!({
            "total": 24500, "number": "2026-0024", "date": "2026-10-03", "description": "Tegenboeking drukwerk almanak",
            "postedBy": "Sam de Penningmeester", "postedAt": "2026-10-03T09:40:00Z",
            "reason": "Verkeerde kostenplaats en bedrag.", "reverses": "2026-0021",
            "lines": [posted("4300", "Drukwerk", Some("Algemeen"), 0, 24500), posted("1100", "Bank", None, 24500, 0)],
            "document": null,
        }),
        "2026-0025" => json!({
            "total": 25400, "number": "2026-0025", "date": "2026-10-03", "description": "Drukwerk almanak",
            "postedBy": "Sam de Penningmeester", "postedAt": "2026-10-03T09:40:00Z",
            "reason": "Verkeerde kostenplaats en bedrag.", "corrects": "2026-0021",
            "lines": [posted("4300", "Drukwerk", Some("Almanakcommissie"), 25400, 0), posted("1100", "Bank", None, 0, 25400)],
            "document": "factuur-2026-118.pdf",
        }),
        "2026-0026" => {
            let mut asset = posted("0100", "Inventaris", Some("100 Algemeen"), 120000, 0);
            asset["asset"] =
                json!({ "line": 1, "date": "2026-10-05", "cost": 120000, "kostenplaats": "Algemeen", "id": null });
            json!({
                "total": 120000, "number": "2026-0026", "date": "2026-10-05", "description": "Geluidsinstallatie",
                "postedBy": "Sam de Penningmeester", "postedAt": "2026-10-05T11:20:00Z",
                "lines": [asset, posted("1100", "Bank", None, 0, 120000)],
                "document": "factuur-2026-131.pdf",
            })
        }
        "2026-0023" => json!({
            "total": 312500, "number": "2026-0023", "date": "2026-10-02", "description": "Contributie oktober",
            "postedBy": "OpenCash automatisch", "postedAt": "2026-10-02T06:00:00Z", "rule": "Congressus-incassobatch, aangezet door Sam de Penningmeester",
            "lines": [posted("1100", "Bank", None, 312500, 0), posted("1200", "Debiteuren", None, 0, 312500)],
            "document": "afschrift-2026-10-02.xml",
        }),
        _ => return Err(laravel::abort(404)),
    };
    Ok(inertia::render(
        "Fixtures/Boeking",
        props! { shell => shell(&variant), "canBook" => writes(&variant.role), entry, kostenplaatsen => kostenplaatsen() },
    ))
}

/// Chooses the form (`uit`, `in`, `overboeking` or `memoriaal`), its state (`balanced`,
/// `unbalanced`, `closed`), the entry a correction starts from, a concept to go on with, and a
/// document to book from.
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

/// Shows the form for a new booking: money out, money in, a transfer between own accounts, or a
/// memoriaal of debet and credit lines.
pub async fn create(Query(query): Query<NewQuery>, Query(variant): Query<Variant>) -> laravel::Result<Page> {
    let correction = (query.correctie == "2026-0021").then(|| {
        json!({ "corrects": "2026-0021", "date": "2026-09-30", "description": "Drukwerk almanak",
                "from": "1100", "document": "factuur-2026-118.pdf" })
    });
    let kind = match query.soort.as_str() {
        "in" | "overboeking" | "memoriaal" => query.soort.as_str(),
        _ if query.concept == "c1" => "memoriaal",
        _ => "uit",
    };
    let line = |account: &str, kostenplaats: Option<&str>, debit: i64, credit: i64| json!({ "account": account, "kostenplaats": kostenplaats, "debit": debit, "credit": credit });
    let (date, lines) = match (query.state.as_str(), query.concept.as_str()) {
        ("balanced", _) | ("closed", _) => (
            if query.state == "closed" {
                "2026-08-15"
            } else {
                "2026-10-03"
            },
            json!([
                line("4300", Some("Almanakcommissie"), 25400, 0),
                line("1100", None, 0, 25400)
            ]),
        ),
        ("unbalanced", _) => (
            "2026-10-03",
            json!([
                line("4300", Some("Almanakcommissie"), 25400, 0),
                line("1100", None, 0, 24500)
            ]),
        ),
        (_, "c1") => (
            "2026-09-30",
            json!([line("1240", None, 60000, 0), line("4200", Some("Algemeen"), 0, 60000)]),
        ),
        _ => ("", json!([])),
    };
    let description = match (lines.as_array().is_some_and(|l| !l.is_empty()), query.concept.as_str()) {
        (_, "c1") => "Vooruitbetaalde zaalhuur",
        (true, _) => "Drukwerk almanak",
        _ => "",
    };
    let concept = match query.concept.as_str() {
        "c2" => {
            json!({ "id": "c2", "date": "2026-10-04", "description": "Taart bestuurswissel", "from": "1000" })
        }
        "c1" => json!({ "id": "c1" }),
        _ => Value::Null,
    };
    let document =
        (query.document == "d1").then(|| json!({ "name": "bon-supermarkt.jpg", "date": "2026-10-04", "cents": 3495 }));
    let split = |account: &str, kostenplaats: &str, btw: &str, cents: i64| json!({ "account": account, "kostenplaats": kostenplaats, "subkostenplaats": (kostenplaats == "Activiteitencommissie").then_some("Gala"), "btw": btw, "cents": cents });
    let lines_money = match (query.state.as_str(), query.correctie.as_str(), query.concept.as_str()) {
        ("split", _, _) => json!([
            split("4010", "Activiteitencommissie", "laag", 2245),
            split("4040", "Activiteitencommissie", "hoog", 1250)
        ]),
        ("verschil", _, _) => json!([
            split("4010", "Activiteitencommissie", "laag", 2245),
            split("4040", "Activiteitencommissie", "hoog", 1050)
        ]),
        (_, "2026-0021", _) => json!([split("4300", "Algemeen", "hoog", 24500)]),
        (_, _, "c2") => json!([split("4010", "Algemeen", "laag", 3495)]),
        _ if query.document == "d1" => json!([split("4010", "Algemeen", "laag", 3495)]),
        _ => json!([{ "account": "", "kostenplaats": "Algemeen", "btw": "hoog", "cents": null }]),
    };
    let errors = if query.state == "closed" {
        json!({ "date": "boekjaarClosed" })
    } else {
        json!({})
    };
    Ok(inertia::render(
        "Fixtures/NieuweBoeking",
        props! {
            shell => shell(&variant),
            kind,
            accounts => accounts(4)?,
            "moneyAccounts" => json!([
                { "number": "1100", "name": "Bank" },
                { "number": "1000", "name": "Kas" },
                { "number": "1101", "name": "Bank Almanakcommissie" },
            ]),
            kostenplaatsen => kostenplaatsen(),
            subkostenplaatsen => subkostenplaatsen(&variant),
            btw => query.btw != "nee",
            today => "2026-10-05",
            lines => lines_money,
            memoriaal => json!({ "date": date, "description": description, "lines": lines }),
            correction,
            concept,
            document,
            errors,
        },
    ))
}

/// A line of an account: date, entry, description, kostenplaats, cents into the account, the other
/// account of the entry, and whether a correction pairs it.
type Line = (
    &'static str,
    &'static str,
    &'static str,
    Option<&'static str>,
    i64,
    &'static str,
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
            json!({ "number": "4300", "name": "Drukwerk", "kind": "lasten" }),
            0,
            vec![
                (
                    "2026-09-14",
                    "2026-0008",
                    "Posters introductie",
                    Some("Algemeen"),
                    6050,
                    "1100 Bank",
                    false,
                ),
                (
                    "2026-09-30",
                    "2026-0021",
                    "Drukwerk almanak",
                    Some("Algemeen"),
                    24500,
                    "1100 Bank",
                    true,
                ),
                (
                    "2026-10-03",
                    "2026-0024",
                    "Tegenboeking drukwerk almanak",
                    Some("Algemeen"),
                    -24500,
                    "1100 Bank",
                    true,
                ),
                (
                    "2026-10-03",
                    "2026-0025",
                    "Drukwerk almanak",
                    Some("Almanakcommissie"),
                    25400,
                    "1100 Bank",
                    false,
                ),
            ],
        ),
        _ => (
            json!({ "number": "1100", "name": "Bank", "kind": "bezitting" }),
            1000000,
            vec![
                (
                    "2026-09-14",
                    "2026-0008",
                    "Posters introductie",
                    None,
                    -6050,
                    "4300 Drukwerk",
                    false,
                ),
                (
                    "2026-09-18",
                    "2026-0015",
                    "Inschrijving studiereis",
                    None,
                    87500,
                    "8100 Deelnemersbijdragen activiteiten",
                    false,
                ),
                (
                    "2026-09-20",
                    "2026-0016",
                    "Bankkosten september",
                    None,
                    -1295,
                    "4600 Bankkosten",
                    false,
                ),
                (
                    "2026-09-27",
                    "2026-0019",
                    "Sponsoring Voorbeeld B.V.",
                    None,
                    50000,
                    "8200 Sponsoring en partners",
                    false,
                ),
                (
                    "2026-09-30",
                    "2026-0021",
                    "Drukwerk almanak",
                    None,
                    -24500,
                    "4300 Drukwerk",
                    true,
                ),
                (
                    "2026-10-02",
                    "2026-0023",
                    "Contributie oktober",
                    None,
                    312500,
                    "8000 Contributie",
                    false,
                ),
                (
                    "2026-10-03",
                    "2026-0024",
                    "Tegenboeking drukwerk almanak",
                    None,
                    24500,
                    "4300 Drukwerk",
                    true,
                ),
                (
                    "2026-10-03",
                    "2026-0025",
                    "Drukwerk almanak",
                    None,
                    -25400,
                    "4300 Drukwerk",
                    false,
                ),
            ],
        ),
    };
    let mut saldo = begin;
    let lines: Vec<Value> = rows
        .into_iter()
        .filter(|row| !hide_corrected || !row.6)
        .map(|(date, entry, description, kostenplaats, cents, counter, corrected)| {
            saldo += cents;
            let (bij, af) = if cents >= 0 { (cents, 0) } else { (0, -cents) };
            json!({
                "date": date, "entry": entry, "description": description, "kostenplaats": kostenplaats.map(numbered),
                "in": bij, "out": af, "saldo": saldo, "corrected": corrected, "counter": counter,
            })
        })
        .collect();
    Ok(inertia::render(
        "Fixtures/Rekening",
        props! {
            shell => shell(&variant),
            account,
            begin => json!({ "date": "2026-09-01", "saldo": begin }),
            end => json!({ "date": "2026-10-03", "saldo": saldo }),
            lines,
            "hideCorrected" => hide_corrected,
            boekjaren => BOEKJAREN.map(|(_, label)| label),
            kostenplaatsen => kostenplaatsen(),
        },
    ))
}
