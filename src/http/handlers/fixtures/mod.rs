// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Pages with synthetic data for the browser journeys (tests/e2e) and the design preview of every
//! screen. Their pages under `Fixtures/` exist only in a `vp build --mode e2e` build, so their
//! routes exist only in the `local` environment (`src/routes/fixtures.rs`).

pub mod beheer;
pub mod boekingen;
pub mod declaraties;
pub mod instellingen;
pub mod kostenplaatsen;
pub mod publiek;
pub mod rapporten;
pub mod werk;

use crate::kvk::extract::Outcome;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

/// Picks a state of a screen (`?state=empty`), the role that views it (`?role=kascommissie`) and a
/// banner of the vereniging's status (`?banner=pending`), or an open takeover request
/// (`?banner=overname`).
#[laravel::query]
pub struct Variant {
    #[default]
    state: String,
    #[default]
    role: String,
    #[default]
    banner: String,
    /// `uit` shows the vereniging with subkostenplaatsen off (docs/ARCHITECTURE.md 4.5).
    #[default]
    subkostenplaatsen: String,
    /// The outcome of the last check of a KvK extract on a pending overview, such as `altered`.
    kvk: Option<Outcome>,
}

/// Whether the role reads the whole ledger: the penningmeester, the aspirant-penningmeester, the
/// bestuur and the kascommissie.
fn reads_ledger(role: &str) -> bool {
    matches!(role, "" | "penningmeester" | "aspirant" | "bestuur" | "kascommissie")
}

/// Whether the role books and changes things: only the penningmeester.
fn writes(role: &str) -> bool {
    matches!(role, "" | "penningmeester")
}

/// The frame as each role sees it (docs/ARCHITECTURE.md 4.5): the penningmeester (the default),
/// the aspirant-penningmeester, who sees what the penningmeester sees and changes nothing, the
/// bestuur, the declaratie-indiener and the kascommissie, who reads everything and changes nothing.
fn shell(variant: &Variant) -> Value {
    let role = variant.role.as_str();
    let item = |href: &str, page: &str| json!({ "href": href, "page": page });
    let penningmeester = matches!(role, "" | "penningmeester" | "aspirant");
    let mut items = vec![item("/_fixtures/home", "overzicht")];
    if reads_ledger(role) {
        let mut boekingen = vec![
            item("/_fixtures/kas", "kas"),
            item("/_fixtures/vaste-activa", "vasteActiva"),
        ];
        // Concepten are the own drafts of whoever books.
        if writes(role) {
            boekingen.insert(
                0,
                json!({ "href": "/_fixtures/boekingen/concepten", "page": "concepten", "count": 2 }),
            );
        }
        if penningmeester {
            boekingen.insert(
                0,
                json!({ "href": "/_fixtures/te-verwerken", "page": "teVerwerken", "count": 5 }),
            );
            boekingen.push(item("/_fixtures/boekingen/terugkerend", "terugkerend"));
        }
        items.push(json!({ "href": "/_fixtures/boekingen", "page": "boekingen", "children": boekingen }));
        let documenten = if penningmeester {
            json!({ "href": "/_fixtures/documenten", "page": "documenten", "count": 2 })
        } else {
            item("/_fixtures/documenten", "documenten")
        };
        items.push(documenten);
    }
    let mut declaraties = Vec::new();
    if penningmeester {
        declaraties.push(json!({ "href": "/_fixtures/declaraties/beoordelen", "page": "beoordelen", "count": 4 }));
    }
    // NOTE: docs/ARCHITECTURE.md 6.1: the bestuur and the kascommissie see the register.
    if reads_ledger(role) {
        declaraties.push(item("/_fixtures/betalingen-aan-personen", "betalingenAanPersonen"));
    }
    let declaraties_href = if role.is_empty() {
        "/_fixtures/declaraties".to_owned()
    } else {
        format!("/_fixtures/declaraties?role={role}")
    };
    items.push(json!({ "href": declaraties_href, "page": "declaraties", "children": declaraties }));
    if reads_ledger(role) {
        items.push(json!({ "page": "rapporten", "children": [
            item("/_fixtures/rapporten/grootboek", "grootboek"),
            item("/_fixtures/rapporten/saldibalans", "saldibalans"),
            item("/_fixtures/rapporten/balans", "balans"),
            item("/_fixtures/rapporten/reserves", "reserves"),
            item("/_fixtures/rapporten/resultaat", "resultaat"),
            item("/_fixtures/rapporten/kostenplaatsen", "kostenplaatsRapport"),
            item("/_fixtures/rapporten/btw", "btw"),
        ] }));
        items.push(item("/_fixtures/jaarafsluiting", "jaarafsluiting"));
    }
    let mut navigation = vec![
        json!({ "items": items }),
        json!({ "group": "voorbeeld", "items": [item("/_fixtures/components", "onderdelen")] }),
    ];
    if matches!(role, "" | "penningmeester" | "aspirant" | "bestuur") {
        navigation.push(json!({ "end": true, "items": [item("/_fixtures/instellingen", "instellingen")] }));
    }
    let (name, email) = match role {
        "bestuur" => ("Robin de Voorzitter", "voorzitter@example.org"),
        "declaratieIndiener" => ("Eva Visser", "eva@example.org"),
        "kascommissie" => ("Kim van de Kascommissie", "kascommissie@example.org"),
        "aspirant" => ("Noa de Aspirant", "aspirant@example.org"),
        _ => ("Sam de Penningmeester", "penningmeester@example.org"),
    };
    let banner = match variant.banner.as_str() {
        "pending" => json!({ "kind": "pending", "extract": true, "question": null }),
        "question" => json!({ "kind": "pending", "extract": true, "question": {
            "id": 1,
            "text": "Kunnen jullie een link sturen naar de statuten of de ledenlijst van het bestuur op jullie website?",
            "answered": false,
            "canAnswer": true,
        } }),
        "answered" => json!({ "kind": "pending", "extract": true, "question": {
            "id": 1,
            "text": "Kunnen jullie een link sturen naar de statuten of de ledenlijst van het bestuur op jullie website?",
            "answered": true,
            "canAnswer": true,
        } }),
        "rejected" => json!({ "kind": "rejected", "reason": "not_a_vereniging", "date": "2026-11-12" }),
        "objection" => json!({ "kind": "objection", "reason": "not_a_vereniging", "date": "2026-10-20" }),
        "readonly" => json!({ "kind": "readonly", "date": "2026-11-12" }),
        "suspended" => {
            json!({ "kind": "suspended", "reason": "Er ging spam via OpenCash uit naar adressen buiten de vereniging." })
        }
        "leaving" => json!({ "kind": "leaving", "date": "2026-10-31" }),
        _ => Value::Null,
    };
    json!({
        "vereniging": "Studievereniging Voorbeeld",
        "user": { "name": name, "email": email },
        "account": "/_fixtures/account",
        "navigation": navigation,
        "banner": banner,
        "readOnly": matches!(role, "kascommissie" | "aspirant").then_some(role),
    })
}

/// A row of the default chart of accounts.
#[derive(Deserialize)]
struct DefaultAccount {
    #[serde(rename = "Nummer")]
    number: String,
    #[serde(rename = "Naam (NL)")]
    name: String,
    #[serde(rename = "RGS code")]
    rgs: String,
    #[serde(rename = "B/W")]
    side: String,
    #[serde(rename = "D/C")]
    normal: String,
    #[serde(rename = "Standaard aan")]
    on: String,
}

impl DefaultAccount {
    /// Names the account's kind as the screens show it: bezitting, schuld, eigen vermogen, baten or lasten.
    fn kind(&self) -> &'static str {
        match (self.side.as_str(), self.normal.as_str()) {
            ("W", "C") => "baten",
            ("W", _) => "lasten",
            (_, "D") => "bezitting",
            _ if self.rgs.starts_with("BEiv") => "eigenVermogen",
            _ => "schuld",
        }
    }
}

fn chart() -> laravel::Result<Vec<DefaultAccount>> {
    let chart = include_str!("../../../../docs/research/default-chart-of-accounts.csv");
    Ok(csv::Reader::from_reader(chart.as_bytes())
        .into_deserialize()
        .collect::<Result<_, _>>()?)
}

/// Lists the default chart's enabled accounts, numbered with `digits` digits, and one kostenplaats's kas.
fn accounts(digits: usize) -> laravel::Result<Vec<Value>> {
    let mut accounts: Vec<Value> = chart()?
        .into_iter()
        .enumerate()
        .filter(|(_, row)| row.on == "ja")
        .map(|(id, row)| {
            json!({
                "value": id + 1,
                "number": format!("{:0<digits$}", row.number),
                "name": row.name,
                "kind": row.kind(),
            })
        })
        .collect();
    accounts.push(json!({
        "value": 1000,
        "number": format!("{:0<digits$}", "1010"),
        "name": "Kas Almanakcommissie",
        "kostenplaats": "Almanakcommissie",
        "kind": "bezitting",
    }));
    accounts.sort_by(|a, b| a["number"].as_str().cmp(&b["number"].as_str()));
    Ok(accounts)
}

/// The active kostenplaatsen with their numbers, for the selects; Lustrumcommissie (330) is inactive.
const KOSTENPLAATSEN: [(&str, &str); 8] = [
    ("100", "Algemeen"),
    ("110", "Bestuur"),
    ("210", "Borrel"),
    ("220", "Bar"),
    ("310", "Activiteitencommissie"),
    ("320", "Reiscommissie"),
    ("340", "Almanakcommissie"),
    ("410", "Huisvesting"),
];

/// The active subkostenplaatsen: kostenplaats, number and name. Kerstdiner (310.03) is inactive.
const SUBKOSTENPLAATSEN: [(&str, &str, &str); 5] = [
    ("Borrel", "210.01", "Borrel november"),
    ("Borrel", "210.02", "Borrel december"),
    ("Activiteitencommissie", "310.01", "Gala"),
    ("Activiteitencommissie", "310.02", "Introweek"),
    ("Reiscommissie", "320.01", "Studiereis"),
];

/// The active kostenplaatsen for a select, each with its number.
fn kostenplaatsen() -> Value {
    KOSTENPLAATSEN
        .iter()
        .map(|&(number, name)| json!({ "value": name, "number": number, "name": name }))
        .collect()
}

/// The number and name of a kostenplaats or subkostenplaats as a line shows it ("210 Borrel").
fn numbered(name: &str) -> String {
    let number = KOSTENPLAATSEN
        .iter()
        .find(|place| place.1 == name)
        .map(|place| place.0)
        .or_else(|| SUBKOSTENPLAATSEN.iter().find(|sub| sub.2 == name).map(|sub| sub.1));
    number.map_or_else(|| name.to_owned(), |number| format!("{number} {name}"))
}

/// The active subkostenplaatsen per kostenplaats, or null when the vereniging has them off.
fn subkostenplaatsen(variant: &Variant) -> Value {
    if variant.subkostenplaatsen == "uit" {
        return Value::Null;
    }
    let mut map = serde_json::Map::new();
    for &(kostenplaats, number, name) in &SUBKOSTENPLAATSEN {
        if let Value::Array(list) = map.entry(kostenplaats).or_insert_with(|| json!([])) {
            list.push(json!({ "value": name, "number": number, "name": name }));
        }
    }
    Value::Object(map)
}

/// Serves a synthetic receipt as the page of a declaratie or a document shows it.
pub async fn receipt(Params(name): Params<String>) -> laravel::Result<Response> {
    let svg = match name.as_str() {
        "papierhandel" => include_str!("../../../../resources/fixtures/bon-papierhandel.svg"),
        "supermarkt" => include_str!("../../../../resources/fixtures/bon-supermarkt.svg"),
        _ => return Err(laravel::abort(404)),
    };

    Ok(svg.with_header("content-type", "image/svg+xml").into_response())
}

/// Chooses the length of the account numbers: 4, 5 or 6 digits (docs/ARCHITECTURE.md 4.8).
#[laravel::query]
pub struct ComponentsQuery {
    #[default = 4]
    digits: usize,
}

/// Renders every shared component once, and every shadcn/ui component in its variants.
pub async fn components(Query(query): Query<ComponentsQuery>, Query(variant): Query<Variant>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Fixtures/Components",
        props! {
            shell => shell(&variant),
            accounts => accounts(query.digits)?,
        },
    ))
}

/// Renders the home page as each role sees it (`?role=`): the penningmeester and the bestuur get
/// the figures, the work waiting and the last entries; the kascommissie the saldibalans beside
/// last year and the contributie against the members; a
/// declaratie-indiener only the own declaraties. `?state=empty` is a new vereniging.
pub async fn home(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    let empty = variant.state == "empty";
    let own_declaraties = json!({ "open": 1, "href": "/_fixtures/declaraties" });
    let view = match variant.role.as_str() {
        "kascommissie" => json!({
            "role": "kascommissie",
            "saldibalans": { "rows": rapporten::saldibalans()["rows"] },
            "contributie": { "members": 248, "fee": 5000, "expected": 1240000, "booked": 1250000 },
        }),
        "declaratieIndiener" => json!({ "role": "declaratieIndiener", "declaraties": own_declaraties }),
        _ if empty => json!({
            "role": "ledger",
            "figures": { "money": 0, "result": 0, "receivable": 0, "budget": { "booked": 0, "total": 0, "percent": 0 } },
            "todo": [],
            "commissies": [],
            "entries": [],
        }),
        _ => json!({
            "role": "ledger",
            "figures": { "money": 1234567, "result": 1140310, "receivable": 45000, "budget": { "booked": 502590, "total": 870000, "percent": 57 } },
            "commissies": kostenplaatsen::commissies(),
            "todo": if variant.role == "bestuur" { json!([]) } else { json!([
                { "href": "/_fixtures/te-verwerken", "kind": "bankLines", "count": 5 },
                { "href": "/_fixtures/declaraties/beoordelen", "kind": "declaraties", "count": 4 },
                { "href": "/_fixtures/documenten", "kind": "documenten", "count": 2 },
                { "href": "/_fixtures/boekingen/concepten", "kind": "concepten", "count": 2 },
            ]) },
            "entries": [
                { "number": "2026-0025", "date": "2026-10-03", "description": "Drukwerk almanak", "kostenplaats": numbered("Almanakcommissie"), "cents": 25400 },
                { "number": "2026-0023", "date": "2026-10-02", "description": "Contributie oktober", "kostenplaats": numbered("Algemeen"), "cents": 312500 },
                { "number": "2026-0022", "date": "2026-10-01", "description": "Huur zaal ALV", "kostenplaats": numbered("Algemeen"), "cents": 18000 },
                { "number": "2026-0020", "date": "2026-09-28", "description": "Bus studiereis Gent", "kostenplaats": numbered("Reiscommissie"), "cents": 145000 },
            ],
        }),
    };
    Ok(inertia::render(
        "Fixtures/Home",
        props! {
            shell => shell(&variant),
            boekjaar => "2026-2027",
            view,
            kvkUittreksel => (variant.banner == "pending").then(|| json!({ "outcome": variant.kvk })),
            overname => (variant.banner == "overname").then(|| json!({
                "name": "Iemand Voorbeeld",
                "boardRole": "voorzitter",
                "requestedAt": "2026-12-15T09:12:00Z",
                "until": "2026-12-29T09:12:00Z",
            })),
        },
    ))
}
