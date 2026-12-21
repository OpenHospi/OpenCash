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
pub mod relaties;
pub mod werk;

use crate::http::handlers::home::{self, Menu};
use crate::kvk::extract::Outcome;
use crate::models::{Asset, relatie};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use opencash_money::Cents;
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
    /// The bank account whose lines alone Te verwerken shows.
    rekening: Option<u32>,
}

/// Whether the role reads the whole ledger: the penningmeester, the aspirant-penningmeester, the
/// bestuur and the kascommissie.
fn reads_ledger(role: &str) -> bool {
    matches!(role, "" | "penningmeester" | "aspirant" | "bestuur" | "kascommissie")
}

/// What is still open as `role` sees it, with the own concepten when `concepten` holds; the figures
/// match the fixtures of the lists they link to.
fn open_work(role: &str, concepten: bool) -> Value {
    let treasurer = matches!(role, "" | "penningmeester" | "aspirant");
    let mut open = Vec::new();
    if treasurer {
        open.push(json!({ "href": "/_fixtures/te-verwerken", "kind": "bankLines", "count": 7 }));
        open.push(json!({ "href": "/_fixtures/declaraties/beoordelen", "kind": "beoordelen", "count": 4 }));
    }
    open.push(json!({ "href": "/_fixtures/declaraties/uitbetalen", "kind": "uitbetalen", "count": 2 }));
    open.push(json!({ "href": "/_fixtures/documenten", "kind": "documenten", "count": 2 }));
    if concepten && (writes(role) || role == "bestuur") {
        open.push(json!({ "href": "/_fixtures/boekingen/concepten", "kind": "concepten", "count": 2 }));
    }
    open.push(json!({
        "href": "/_fixtures/rapporten/openstaande-posten",
        "kind": "openPosten",
        "count": 12,
        "receivable": 45000,
        "payable": 170607,
    }));
    if treasurer {
        open.push(json!({ "href": "/_fixtures/te-verwerken", "kind": "bank", "name": "1100 Bank", "statement": "2026-09-30", "difference": null, "gap": false }));
        open.push(json!({ "href": "/_fixtures/te-verwerken", "kind": "bank", "name": "1110 Spaarrekening", "statement": "2026-06-30", "difference": 1250, "gap": false }));
    }
    open.push(json!({ "href": "/_fixtures/jaarafsluiting", "kind": "boekjaar", "label": "2025", "due": "2026-06-30" }));
    json!(open)
}

/// Adds synthetic amounts as checked cents, as the real reports do.
fn total(amounts: impl IntoIterator<Item = i64>) -> laravel::Result<i64> {
    let mut sum = Cents::ZERO;
    for cents in amounts {
        sum = sum.checked_add(Cents::new(cents)?)?;
    }
    Ok(sum.get())
}

/// Subtracts one synthetic amount from another as checked cents.
fn minus(from: i64, cents: i64) -> laravel::Result<i64> {
    Ok(Cents::new(from)?.checked_sub(Cents::new(cents)?)?.get())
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
    let penningmeester = matches!(role, "" | "penningmeester" | "aspirant");
    let menu = Menu {
        reads: reads_ledger(role),
        te_verwerken: penningmeester.then_some(7),
        concepten: writes(role).then_some(2),
        terugkerend: writes(role),
        documenten: writes(role).then_some(2),
        beoordelen: penningmeester.then_some(4),
        btw: true,
    };
    let declaraties = if role.is_empty() {
        "/_fixtures/declaraties".to_owned()
    } else {
        format!("/_fixtures/declaraties?role={role}")
    };
    let mut navigation = home::navigation(&menu, |page| {
        let href = match page {
            "overzicht" => "/_fixtures/home",
            "boekingen" => "/_fixtures/boekingen",
            "teVerwerken" => "/_fixtures/te-verwerken",
            "concepten" => "/_fixtures/boekingen/concepten",
            "terugkerend" => "/_fixtures/boekingen/terugkerend",
            "kas" => "/_fixtures/kas",
            "documenten" => "/_fixtures/documenten",
            "vasteActiva" => "/_fixtures/vaste-activa",
            "relaties" => "/_fixtures/relaties",
            "declaraties" => return Some(declaraties.clone()),
            "beoordelen" => "/_fixtures/declaraties/beoordelen",
            "alleDeclaraties" => "/_fixtures/declaraties/alle",
            "uitbetalen" => "/_fixtures/declaraties/uitbetalen",
            "betalingenAanPersonen" => "/_fixtures/betalingen-aan-personen",
            "grootboek" => "/_fixtures/rapporten/grootboek",
            "saldibalans" => "/_fixtures/rapporten/saldibalans",
            "balans" => "/_fixtures/rapporten/balans",
            "openstaandePosten" => "/_fixtures/rapporten/openstaande-posten",
            "reserves" => "/_fixtures/rapporten/reserves",
            "resultaat" => "/_fixtures/rapporten/resultaat",
            "kostenplaatsRapport" => "/_fixtures/rapporten/kostenplaatsen",
            "btw" => "/_fixtures/rapporten/btw",
            "herziening" => "/_fixtures/rapporten/herziening",
            "jaarafsluiting" => "/_fixtures/jaarafsluiting",
            "instellingen" if matches!(role, "" | "penningmeester" | "aspirant" | "bestuur") => {
                "/_fixtures/instellingen"
            }
            _ => return None,
        };
        Some(href.to_owned())
    });
    navigation.insert(
        1,
        json!({ "group": "voorbeeld", "items": [{ "href": "/_fixtures/components", "page": "onderdelen" }] }),
    );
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
        "logo": Value::Null,
        "user": { "id": 1, "name": name, "email": email },
        "account": "/_fixtures/account",
        "navigation": navigation,
        "banner": banner,
        "readOnly": matches!(role, "kascommissie" | "aspirant").then_some(role),
        "boekjaar": reads_ledger(role).then(|| json!({
            "list": [
                { "id": 3, "label": "2026-2027", "closed": false },
                { "id": 2, "label": "2025-2026", "closed": true },
                { "id": 1, "label": "2024-2025", "closed": true },
            ],
            "shown": 3,
            "current": 3,
        })),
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
                "openItems": relatie::holds_open_items(&row.rgs),
                "asset": Asset::on_asset_account(&row.rgs),
                "small": Asset::on_small_purchases(&row.rgs),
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

/// The active kostenplaatsen for a form that submits ids: the id of each is its number.
fn kostenplaats_ids() -> Vec<Value> {
    KOSTENPLAATSEN
        .iter()
        .map(|&(number, name)| json!({ "value": number, "number": number, "name": name }))
        .collect()
}

/// The active subkostenplaatsen by the id of their kostenplaats, each with its number without the
/// dot as its id, or null when the vereniging has them off.
fn subkostenplaats_ids(variant: &Variant) -> Value {
    if variant.subkostenplaatsen == "uit" {
        return Value::Null;
    }
    let mut map = serde_json::Map::new();
    for &(kostenplaats, number, name) in &SUBKOSTENPLAATSEN {
        let Some(&(parent, _)) = KOSTENPLAATSEN.iter().find(|place| place.1 == kostenplaats) else {
            continue;
        };
        if let Value::Array(list) = map.entry(parent).or_insert_with(|| json!([])) {
            list.push(json!({ "value": number.replace('.', ""), "number": number, "name": name }));
        }
    }
    Value::Object(map)
}

/// The id of the account numbered `number` in `accounts`, or null.
fn account_id(accounts: &[Value], number: &str) -> Value {
    accounts
        .iter()
        .find(|account| account["number"] == number)
        .map_or(Value::Null, |account| account["value"].clone())
}

/// The bank lines that wait for a booking: with a proposal from the last line of the same
/// counterparty, a repaid declaratie, a possible duplicate, a Congressus collection and a storno
/// that differs from its invoices.
fn bank_lines(accounts: &[Value], variant: &Variant) -> Vec<Value> {
    let proposal = |number: &str, kostenplaats: Option<&str>, sub: Option<&str>| {
        json!({
            "account": account_id(accounts, number),
            "kostenplaats": kostenplaats.and_then(|number| number.parse::<u32>().ok()),
            "subkostenplaats": sub.and_then(|number| number.replace('.', "").parse::<u32>().ok()),
        })
    };
    let line = |id: u32, date: &str, counterparty: &str, description: &str, cents: i64, proposal: Value| {
        json!({
            "id": id, "account": "Bank", "date": date, "counterparty": counterparty, "iban": null,
            "description": description, "code": null, "cents": cents, "proposal": proposal,
            "recurring": null, "congressus": null, "tarieven": { "hoog": 21, "laag": 9 }, "possibleDuplicate": false,
        })
    };
    let borrel = (variant.subkostenplaatsen != "uit").then_some("210.01");
    let mut declaratie = proposal("1410", None, None);
    declaratie["declaratie"] = json!(14);
    let mut duplicate = line(
        5,
        "2026-09-30",
        "Studievereniging Voorbeeld",
        "Sponsoring almanak",
        15000,
        Value::Null,
    );
    duplicate["possibleDuplicate"] = json!(true);
    let mut batch = line(
        6,
        "2026-10-02",
        "Studievereniging Voorbeeld",
        "SEPA incasso batch",
        5710,
        Value::Null,
    );
    batch["congressus"] = json!({ "storno": false, "invoices": [{ "number": "2026-0412", "cents": 4500 }, { "number": "2026-0418", "cents": 1210 }], "difference": 0 });
    let mut storno = line(
        7,
        "2026-10-03",
        "J. Bakker",
        "Storno 2026-0412 MD06",
        -4000,
        Value::Null,
    );
    storno["congressus"] =
        json!({ "storno": true, "invoices": [{ "number": "2026-0412", "cents": 4500 }], "difference": -500 });
    vec![
        line(
            1,
            "2026-09-29",
            "Drukkerij Voorbeeld",
            "Factuur 2026-118",
            -25400,
            proposal("4300", Some("340"), None),
        ),
        line(
            2,
            "2026-09-29",
            "J. de Vries",
            "Contributie 2026-2027",
            2500,
            proposal("8000", Some("100"), None),
        ),
        line(
            3,
            "2026-09-30",
            "Voorbeeld Catering",
            "Borrel 26-09",
            -18750,
            proposal("4010", Some("210"), borrel),
        ),
        line(4, "2026-09-30", "E. Visser", "Declaratie 14", -3495, declaratie),
        duplicate,
        batch,
        storno,
    ]
}

/// Serves a synthetic receipt as the page of a declaratie or a document shows it.
pub async fn receipt(Params(name): Params<String>) -> laravel::Result<Response> {
    let svg = match name.as_str() {
        "papierhandel" => include_str!("../../../../resources/fixtures/bon-papierhandel.svg"),
        "supermarkt" => include_str!("../../../../resources/fixtures/bon-supermarkt.svg"),
        "drukkerij" => include_str!("../../../../resources/fixtures/factuur-drukkerij.svg"),
        "zaalverhuur" => include_str!("../../../../resources/fixtures/factuur-zaalverhuur.svg"),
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

/// Renders the real home page as each role sees it (`?role=`): the penningmeester and the bestuur
/// get the figures, the work waiting and the last entries; the kascommissie the saldibalans beside
/// last year and the contributie; a declaratie-indiener only the own declaraties. `?state=empty`
/// is a new vereniging with its "Aan de slag" list.
pub async fn home(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    let role = variant.role.as_str();
    let empty = variant.state == "empty";
    let start = (empty && matches!(role, "" | "penningmeester" | "aspirant")).then(|| {
        let items = [
            ("overstap", "/_fixtures/beginbalans", false),
            ("beginbalans", "/_fixtures/beginbalans", true),
            ("congressus", "/_fixtures/instellingen/inloggen", false),
            ("mollie", "/_fixtures/instellingen/koppelingen", false),
            ("bank", "/_fixtures/te-verwerken", false),
            ("bestuur", "/_fixtures/instellingen/gebruikers", false),
        ];
        json!({
            "items": items.map(|(item, href, done)| json!({ "item": item, "href": href, "done": done, "skipped": false })),
            "canSkip": writes(role),
        })
    });
    let commissies = kostenplaatsen::commissies()?;
    let ledger = (reads_ledger(role) && role != "kascommissie").then(|| {
        if empty {
            return json!({
                "canBook": writes(role),
                "figures": { "money": 0, "result": 0, "receivable": 0, "lasten": 0, "budget": null },
                "todo": [],
                "commissies": [],
                "entries": [],
            });
        }
        let todo = open_work(role, true);
        let entry = |id: u32, number: &str, date: &str, description: &str, kostenplaats: &str, cents: i64| {
            json!({ "id": id, "number": number, "date": date, "description": description, "kostenplaats": numbered(kostenplaats), "cents": cents })
        };
        json!({
            "canBook": writes(role),
            "figures": {
                "money": 1234567,
                "result": 1140310,
                "receivable": 45000,
                "lasten": 502590,
                "budget": { "booked": 502590, "total": 870000, "percent": 57, "near": 0, "over": 0 },
            },
            "todo": todo,
            "commissies": commissies,
            "entries": [
                entry(25, "2026-0025", "2026-10-03", "Drukwerk almanak", "Almanakcommissie", 25400),
                entry(23, "2026-0023", "2026-10-02", "Contributie oktober", "Algemeen", 312500),
                entry(22, "2026-0022", "2026-10-01", "Huur zaal ALV", "Algemeen", 18000),
                entry(20, "2026-0020", "2026-09-28", "Bus studiereis Gent", "Reiscommissie", 145000),
            ],
        })
    });
    let kascommissie = (role == "kascommissie").then(|| {
        let rows: Vec<Value> = rapporten::saldibalans()["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(index, row)| {
                let mut row = row.clone();
                row["id"] = json!(index + 1);
                row
            })
            .collect();
        json!({
            "previous": "2025-2026",
            "contributie": { "cents": 1250000, "href": "/_fixtures/rekening?nummer=8000" },
            "rows": rows,
        })
    });
    let declaraties = (role == "declaratieIndiener")
        .then(|| json!({ "open": 1, "href": "/_fixtures/declaraties?role=declaratieIndiener" }));
    Ok(inertia::render(
        "Home",
        props! {
            shell => shell(&variant),
            aanDeSlag => start,
            kvkUittreksel => (variant.banner == "pending").then(|| json!({ "outcome": variant.kvk })),
            overname => (variant.banner == "overname").then(|| json!({
                "name": "Iemand Voorbeeld",
                "boardRole": "voorzitter",
                "requestedAt": "2026-12-15T09:12:00Z",
                "until": "2026-12-29T09:12:00Z",
            })),
            pontoConsent => Value::Null,
            ledger,
            kascommissie,
            declaraties,
        },
    ))
}
