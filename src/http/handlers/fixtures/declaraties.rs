// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The work queues: bank lines to process and declaraties to submit and review.

use laravel::inertia::{self, Page, props};
use serde_json::{Value, json};

use laravel::prelude::*;

use super::{
    Variant, account_id, accounts, bank_lines, kostenplaats_ids, kostenplaatsen, numbered, shell, subkostenplaats_ids,
    subkostenplaatsen, writes,
};
use crate::http::handlers::declaratie_overview::{OverviewQuery, Sort};
use crate::http::table::{self, Dir, Facet, TableQuery};
use crate::models::{DeclaratieStatus, UserId};

/// Shows the bank lines that wait for a booking, with the bank balance against the ledger, and the
/// Congressus sale invoices that wait as proposals; with `?state=bankwijziging` a booked line the
/// bank changed afterwards, with `?state=valuta` a line in another currency, and `?banner=ponto-verlopen` and `?banner=ponto-onbereikbaar` with
/// reading through Ponto stopped; `?rekening=1` or `2` shows one bank account's lines.
pub async fn te_verwerken(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    let mut ledger = accounts(4)?;
    for account in &mut ledger {
        account["parked"] = json!(false);
    }
    let id = |number: &str| account_id(&ledger, number);
    let invoice = |id: u32, number: &str, addressee: &str, cents: i64, receivable: Value, rates: Value| {
        json!({ "id": id, "congressusId": 5100 + id, "number": number, "addressee": addressee, "status": "open",
                "date": "2026-10-01", "receivable": cents, "receivableAccount": receivable, "rates": rates,
                "blocked": null, "writeOff": null })
    };
    let mut blocked = invoice(4, "2026-0431", "J. Bakker", 3000, id("1210"), json!([]));
    blocked["blocked"] = json!("pricesDisagree");
    let mut uncollectible = invoice(5, "2026-0207", "K. Smit", 4500, id("1210"), json!([]));
    uncollectible["status"] = json!("uncollectible");
    uncollectible["writeOff"] = json!(4500);
    let invoices = json!([
        invoice(
            1,
            "2026-0412",
            "J. de Vries",
            4500,
            id("1210"),
            json!([{ "percentage": 0, "btw": 0, "revenue": 4500, "account": id("8000") }])
        ),
        invoice(
            2,
            "2026-0418",
            "Voorbeeld BV",
            1210,
            id("1200"),
            json!([{ "percentage": 21, "btw": 210, "revenue": 1000, "account": null }])
        ),
        invoice(
            3,
            "2026-0420",
            "J. de Vries",
            -4500,
            id("1210"),
            json!([{ "percentage": 0, "btw": 0, "revenue": -4500, "account": id("8000") }])
        ),
        blocked,
        uncollectible,
    ]);
    Ok(inertia::render(
        "TeVerwerken/Index",
        props! {
            shell => shell(&variant),
            "canBook" => writes(&variant.role),
            due => json!([]),
            mollie => json!([]),
            settlements => json!([]),
            "mollieInvoices" => json!([]),
            "mollieRefused" => json!([]),
            "automaticStill" => Value::Null,
            accounts => json!([
                { "id": 1, "name": "Bank", "bankCode": "RABO", "iban": "NL05 TEST 0417 1643 00", "open": 7,
                  "figures": { "statement": "2026-09-30", "bank": 1234567, "ledger": 1209567, "difference": 25000, "gap": false, "ponto": false } },
                { "id": 2, "name": "Bank Almanakcommissie", "bankCode": "TEST", "iban": "NL61 TEST 0001 2345 67", "open": 0,
                  "figures": { "statement": "2026-09-30", "bank": 98000, "ledger": 98000, "difference": 0, "gap": false, "ponto": false } },
            ]),
            rekening => variant.rekening,
            lines => if variant.rekening == Some(2) { json!([]) } else { json!(bank_lines(&ledger, &variant)) },
            "foreignLines" => if variant.state == "valuta" {
                json!([{ "id": 41, "account": "Bank", "date": "2026-09-14", "counterparty": "Synthetic Print Ltd",
                         "iban": "GB-SYNTH-0042", "description": "Invoice 77 posters", "currency": "GBP", "amount": "-149.5" }])
            } else {
                json!([])
            },
            parked => 0,
            "changedByBank" => if variant.state == "bankwijziging" {
                json!([{ "id": 31, "account": "Bank", "date": "2026-09-12", "counterparty": "Drukkerij Synthetisch",
                         "description": "Factuur 2026-118", "cents": -18_150, "changes": [{ "part": "amount", "old": -18_150, "new": -18_510 }, { "part": "description", "old": "Factuur 2026-118", "new": "Factuur 2026-118 creditnota" }],
                         "entry": 21 }])
            } else {
                json!([])
            },
            invoices,
            receivables => json!({ "ledger": 13210, "congressus": 10210 }),
            "ledgerAccounts" => ledger,
            assetSettings => json!({ "activeringsgrens": 45000, "afschrijvingstermijn": 5 }),
            kostenplaatsen => kostenplaats_ids(),
            subkostenplaatsen => subkostenplaats_ids(&variant),
            relaties => json!([]),
            "pontoConsent" => match variant.banner.as_str() {
                "ponto-verlopen" => json!({ "endsAt": null, "account": null, "lapsed": true, "stopped": null, "readAt": "2026-12-18T15:00:00Z" }),
                "ponto-onbereikbaar" => json!({ "endsAt": null, "account": null, "lapsed": false, "stopped": "unreachable", "readAt": "2026-12-18T15:00:00Z" }),
                _ => Value::Null,
            },
        },
    ))
}

/// The real Te verwerken with two days of Mollie payments waiting, the first with a payment link
/// remembered, the last choice and one without a proposal, the second with a refund of a booked
/// payment, a settlement whose costs wait, an invoice whose btw waits and a refused top-up; with
/// `?state=stilgezet` automatic booking stands still.
pub async fn mollie(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    let mut ledger = accounts(4)?;
    let id = |number: &str| account_id(&ledger, number);
    let coding = |number: &str, btw: Option<&str>| json!({ "account": id(number), "kostenplaats": null, "subkostenplaats": null, "btw": btw });
    let gala = coding("8100", None);
    let days = json!([
        {
            "on": "2026-09-15", "count": 3, "cents": 8_500, "tarieven": { "hoog": 21, "laag": 9 },
            "rows": [
                { "id": 1, "kind": "payment", "cents": 2_500, "description": "Ticket gala", "coding": gala.clone(), "origin": "rule", "fixed": false },
                { "id": 2, "kind": "payment", "cents": 3_500, "description": "Ticket gala", "coding": gala.clone(), "origin": "last", "fixed": false },
                { "id": 3, "kind": "payment", "cents": 2_500, "description": "Contributie 2026-2027", "coding": null, "origin": null, "fixed": false },
            ],
        },
        {
            "on": "2026-09-16", "count": 1, "cents": -2_500, "tarieven": { "hoog": 21, "laag": 9 },
            "rows": [
                { "id": 4, "kind": "refund", "cents": -2_500, "description": "Ticket gala", "coding": gala.clone(), "origin": "original", "fixed": true },
            ],
        },
    ]);
    let settlements = json!([
        { "id": 1, "on": "2026-09-30", "amount": 3_975, "revenue": 4_290, "costs": 315, "account": id("4610"), "kostenplaats": null, "subkostenplaats": null },
    ]);
    let mollie_invoices = json!([
        { "id": 1, "on": "2026-10-01", "reference": "2026.10001", "btw": 55, "gross": 315, "account": id("4610"), "kostenplaats": null, "subkostenplaats": null },
    ]);
    let kosten = id("4610");
    let mollie_refused = json!([{ "id": 9, "on": "2026-09-20", "kind": "topup", "cents": 5_000 }]);
    for account in &mut ledger {
        account["parked"] = json!(false);
    }

    Ok(inertia::render(
        "TeVerwerken/Index",
        props! {
            shell => shell(&variant),
            "canBook" => writes(&variant.role),
            due => json!([]),
            mollie => days,
            settlements,
            "mollieInvoices" => mollie_invoices,
            "mollieRefused" => mollie_refused,
            "automaticStill" => (variant.state == "stilgezet").then_some("Sam de Penningmeester"),
            rekening => Value::Null,
            accounts => json!([
                { "id": 1, "name": "Bank", "bankCode": "RABO", "iban": "NL05 TEST 0417 1643 00", "open": 1,
                  "figures": { "statement": "2026-10-05", "bank": 1234567, "ledger": 1234567, "difference": 0, "gap": false, "ponto": false } },
            ]),
            lines => json!([{
                "id": 21, "account": "Bank", "date": "2026-10-05", "counterparty": "Mollie B.V.", "iban": null,
                "description": "Factuur 2026.10001", "code": null, "cents": -315,
                "proposal": { "account": kosten, "kostenplaats": null, "subkostenplaats": null, "mollieInvoice": "2026.10001" },
                "recurring": null, "congressus": null, "tarieven": { "hoog": 21, "laag": 9 }, "possibleDuplicate": false,
            }]),
            parked => 0,
            "changedByBank" => json!([]),
            "foreignLines" => json!([]),
            invoices => json!([]),
            receivables => Value::Null,
            ledgerAccounts => ledger,
            assetSettings => json!({ "activeringsgrens": 45000, "afschrijvingstermijn": 5 }),
            kostenplaatsen => kostenplaatsen(),
            subkostenplaatsen => subkostenplaatsen(&variant),
            relaties => json!([]),
            "pontoConsent" => Value::Null,
        },
    ))
}

/// Lists the signed-in member's own declaraties, with the form to submit one; each row opens its page.
pub async fn index(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    let role = if variant.role.is_empty() {
        String::new()
    } else {
        format!("?role={}", variant.role)
    };
    let row = |id: u32, date: &str, description: &str, cents: i64, status: &str, reason: Option<&str>| {
        json!({ "id": id, "href": format!("/_fixtures/declaraties/{id}{role}"), "date": date, "description": description,
                "cents": cents, "status": status, "reason": reason })
    };
    Ok(inertia::render(
        "Declaraties/Index",
        props! {
            shell => shell(&variant),
            declaraties => json!([
                row(14, "2026-09-26", "Boodschappen borrel", 3495, "uitbetaald", None),
                row(17, "2026-09-29", "Treinkaartje sponsorgesprek", 1840, "goedgekeurd", None),
                row(19, "2026-10-01", "Plakband en stiften", 1299, "ingediend", None),
                row(12, "2026-09-12", "Taxi na feest", 4500, "afgewezen", Some("Geen bon bijgevoegd.")),
            ]),
            previous => json!({ "iban": masked("NL30 TEST 0002 4455 88"), "holder": "Eva Visser" }),
            prefill => Value::Null,
            lateBefore => "2026-08-02",
            deadlineDays => 60,
        },
    ))
}

/// Shows an IBAN with only its country, check digits and last four digits.
fn masked(iban: &str) -> Value {
    let digits: String = iban.chars().filter(|c| !c.is_whitespace()).collect();
    let end = digits.get(digits.len().saturating_sub(4)..).unwrap_or_default();
    let (head, tail) = (digits.get(..4).unwrap_or_default(), end.get(..2).unwrap_or_default());
    json!({ "shown": format!("{head} •••• •••• ••{tail} {}", end.get(2..).unwrap_or_default()), "end": end })
}

/// Shows one declaratie: its receipt, lines, status and history, with Goedkeuren and Afwijzen for
/// the penningmeester while it waits (docs/ARCHITECTURE.md 4.5).
pub async fn show(Params(id): Params<String>, Query(variant): Query<Variant>) -> laravel::Result<Page> {
    // NOTE: docs/ARCHITECTURE.md 4.5: the penningmeester, the aspirant-penningmeester and the
    // kascommissie read every declaratie with its IBAN; the submitter sees only its last digits.
    let reads_all = matches!(
        variant.role.as_str(),
        "" | "penningmeester" | "aspirant" | "kascommissie"
    );
    let iban = |iban: &str, holder: &str| {
        if reads_all {
            json!({ "shown": iban, "holder": holder })
        } else {
            masked(iban)
        }
    };
    let line = |category: &str, kostenplaats: &str, cents: i64| json!({ "category": category, "kostenplaats": numbered(kostenplaats), "cents": cents });
    let step = |status: &str, at: &str, by: &str| json!({ "status": status, "at": at, "by": by });
    let receipt = |name: &str, page: Option<&str>| json!({ "name": name, "pages": page.map(|page| vec![format!("/_fixtures/bon/{page}")]).unwrap_or_default() });
    let declaratie = match id.as_str() {
        "19" => json!({
            "id": 19, "description": "Plakband en stiften", "status": "ingediend", "by": "A. Jansen", "at": "2026-10-01T14:40:00Z",
            "date": "2026-10-01", "kind": null, "newIban": reads_all, "lateReason": null,
            "iban": iban("NL13 TEST 0123 4567 89", "A. Jansen"), "total": 1299,
            "lines": [],
            "history": [step("ingediend", "2026-10-01T14:40:00Z", "A. Jansen")],
            "receipt": receipt("bon-papierhandel.jpg", Some("papierhandel")),
        }),
        "14" => json!({
            "id": 14, "description": "Boodschappen borrel", "status": "uitbetaald", "by": "Eva Visser", "at": "2026-09-26T19:12:00Z",
            "date": "2026-09-26", "kind": "aankoop", "newIban": false, "lateReason": null,
            "iban": iban("NL30 TEST 0002 4455 88", "Eva Visser"), "total": 3495,
            "lines": if reads_all { json!([line("4010 Eten en drinken", "Activiteitencommissie", 2245), line("4040 Materialen en decoratie", "Activiteitencommissie", 1250)]) } else { json!([]) },
            "history": [
                step("ingediend", "2026-09-26T19:12:00Z", "Eva Visser"),
                step("goedgekeurd", "2026-09-27T10:05:00Z", "Sam de Penningmeester"),
                step("uitbetaald", "2026-09-30T09:00:00Z", "Sam de Penningmeester"),
            ],
            "receipt": receipt("bon-supermarkt.jpg", Some("supermarkt")),
        }),
        "17" => json!({
            "id": 17, "description": "Treinkaartje sponsorgesprek", "status": "goedgekeurd", "by": "Eva Visser", "at": "2026-09-29T08:30:00Z",
            "date": "2026-09-28", "kind": "eigen_kosten", "newIban": false, "lateReason": null,
            "iban": iban("NL30 TEST 0002 4455 88", "Eva Visser"), "total": 1840,
            "lines": if reads_all { json!([line("4020 Vervoer, reis en verblijf", "Algemeen", 1840)]) } else { json!([]) },
            "history": [
                step("ingediend", "2026-09-29T08:30:00Z", "Eva Visser"),
                step("goedgekeurd", "2026-09-29T17:45:00Z", "Sam de Penningmeester"),
            ],
            "receipt": receipt("treinkaartje.pdf", None),
        }),
        "12" => json!({
            "id": 12, "description": "Taxi na feest", "status": "afgewezen", "by": "Eva Visser", "at": "2026-09-12T02:10:00Z",
            "date": "2026-06-30", "kind": null, "newIban": false, "lateReason": "De taxi werd pas na de zomer vergoed door de commissie.",
            "iban": iban("NL30 TEST 0002 4455 88", "Eva Visser"), "total": 4500,
            "lines": [],
            "history": [
                step("ingediend", "2026-09-12T02:10:00Z", "Eva Visser"),
                { "status": "afgewezen", "at": "2026-09-13T11:00:00Z", "by": "Sam de Penningmeester", "reason": "Geen bon bijgevoegd." },
            ],
            "receipt": null,
        }),
        _ => return Err(laravel::abort(404)),
    };
    // NOTE: docs/ARCHITECTURE.md 4.5: the submitter gives no account or kostenplaats; the
    // penningmeester sets them, and the subkostenplaats, when approving.
    let review = if writes(&variant.role) && declaratie["status"] == "ingediend" {
        let mut review = choices(&variant)?;
        review["assessment"] = assessment(declaratie["total"].as_i64().unwrap_or_default(), true);
        review
    } else {
        Value::Null
    };
    Ok(inertia::render(
        "Declaraties/Show",
        props! {
            shell => shell(&variant),
            review,
            declaratie,
        },
    ))
}

/// What a review chooses from: the lasten accounts, the kostenplaatsen and subkostenplaatsen.
fn choices(variant: &Variant) -> laravel::Result<Value> {
    let lasten: Vec<Value> = accounts(4)?
        .into_iter()
        .filter(|account| account["kind"] == "lasten")
        .map(|mut account| {
            account["parked"] = json!(false);
            account
        })
        .collect();
    Ok(json!({
        "accounts": lasten,
        "kostenplaatsen": kostenplaatsen(),
        "subkostenplaatsen": subkostenplaatsen(variant),
        "vereniging": "Studievereniging Voorbeeld",
    }))
}

/// The btw and budget room of one declaratie's review; Activiteitencommissie is near its budget.
fn assessment(cents: i64, btw: bool) -> Value {
    json!({
        "btw": btw,
        "tarieven": { "hoog": 21, "laag": 9 },
        "budgets": { "Activiteitencommissie": { "near": 1500, "over": 0 } },
        "simplified": cents <= 10_000,
    })
}

/// Shows the queue of submitted declaraties with the receipt of the selected one; with
/// `?state=goedkeuren` the first opens on its booking fields and with `?state=afwijzen` on its
/// reason.
pub async fn beoordelen(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    // Prijzen pubquiz came in late, from before the vereniging was btw-plichtig, Parkeren studiereis
    // goes to a new IBAN without a receipt, and the penningmeester's own waits for a second person.
    let queue = json!([
        { "id": 19, "href": "/_fixtures/declaraties/19", "date": "2026-10-01", "person": "A. Jansen", "description": "Plakband en stiften", "cents": 1299,
          "iban": "NL13 TEST 0123 4567 89", "newIban": false, "late": false, "own": false, "receipt": "/_fixtures/bon/papierhandel",
          "assessment": assessment(1299, true) },
        { "id": 20, "href": "/_fixtures/declaraties/20", "date": "2026-07-02", "person": "B. de Boer", "description": "Prijzen pubquiz", "cents": 2750,
          "iban": "NL62 TEST 0123 4567 80", "newIban": false, "late": true, "own": false, "receipt": "/_fixtures/bon/papierhandel",
          "assessment": assessment(2750, false) },
        { "id": 21, "href": "/_fixtures/declaraties/21", "date": "2026-10-02", "person": "C. Visser", "description": "Parkeren studiereis", "cents": 1500,
          "iban": "NL30 TEST 0002 4455 88", "newIban": true, "late": false, "own": false, "receipt": null,
          "assessment": assessment(1500, true) },
        { "id": 22, "href": "/_fixtures/declaraties/22", "date": "2026-10-03", "person": "Sam de Penningmeester", "description": "Postzegels uitnodigingen", "cents": 980,
          "iban": "NL44 TEST 0987 6543 21", "newIban": false, "late": false, "own": true, "receipt": "/_fixtures/bon/supermarkt",
          "assessment": null },
    ]);
    Ok(inertia::render(
        "Declaraties/Beoordelen",
        props! {
            shell => shell(&variant),
            choices => if writes(&variant.role) { choices(&variant)? } else { Value::Null },
            queue,
            step => variant.state.as_str(),
        },
    ))
}

/// Every declaratie of the boekjaar, searched, filtered, counted, sorted and paged as the real list
/// does: 64 from eight members, the newest first.
pub async fn alle(
    Query(variant): Query<Variant>,
    Query(table): Query<TableQuery>,
    Query(query): Query<OverviewQuery>,
) -> laravel::Result<Page> {
    const PEOPLE: [&str; 8] = [
        "Anna de Vries",
        "Bram Jansen",
        "Daan Bakker",
        "Eva Visser",
        "Fleur Smit",
        "Jesse Mulder",
        "Lotte de Boer",
        "Milan Bos",
    ];
    const WHAT: [&str; 8] = [
        "Boodschappen borrel",
        "Drukwerk almanak",
        "Treinkaartje studiereis",
        "Taart bestuurswissel",
        "Prijzen pubquiz",
        "Lunch commissie",
        "Decoratie gala",
        "Kopieerkosten",
    ];
    const STATUSES: [DeclaratieStatus; 4] = [
        DeclaratieStatus::Uitbetaald,
        DeclaratieStatus::Goedgekeurd,
        DeclaratieStatus::Afgewezen,
        DeclaratieStatus::Ingediend,
    ];
    let mut status = Facet::of(query.status);
    let mut persoon = Facet::new(query.persoon, (1..=8).map(UserId::from).collect());
    let wanted = table.search().map(str::to_lowercase);
    let mut rows = Vec::new();
    for n in (1_i64..=64).rev() {
        let at = usize::try_from(n)?;
        let (person, description) = (PEOPLE[at % 8], WHAT[(at * 3) % 8]);
        // The newest declaraties still wait; the older ones are decided or paid.
        let state = if n > 56 {
            DeclaratieStatus::Ingediend
        } else {
            STATUSES[at % 3]
        };
        let who = UserId::from(i64::try_from(at % 8)? + 1);
        if wanted.as_deref().is_some_and(|wanted| {
            !description.to_lowercase().contains(wanted) && !person.to_lowercase().contains(wanted)
        }) {
            continue;
        }
        let keeps = [status.keeps(&[state]), persoon.keeps(&[who])];
        if table::others(&keeps, 0) {
            status.count(&[state]);
        }
        if table::others(&keeps, 1) {
            persoon.count(&[who]);
        }
        if keeps.iter().all(|keeps| *keeps) {
            let days = (n - 1) * 3;
            rows.push(json!({
                "id": n, "href": format!("/declaraties/{n}"),
                "date": format!("2026-{:02}-{:02}", 1 + days / 28 % 12, 1 + days % 28),
                "person": person, "description": description, "cents": 750 + n * 137,
                "iban": (n % 9 != 0).then(|| format!("NL{:02} TEST 0{:03} 4567 89", n % 90 + 10, n)),
                "status": state,
            }));
        }
    }
    let sorted = table.sorted(query.sort, Dir::Desc);
    let text = |row: &Value, key: &str| row[key].as_str().unwrap_or_default().to_lowercase();
    match sorted.column {
        Sort::Datum => sorted.sort_by(&mut rows, |row| text(row, "date")),
        Sort::Omschrijving => sorted.sort_by(&mut rows, |row| text(row, "description")),
        Sort::Persoon => sorted.sort_by(&mut rows, |row| text(row, "person")),
        Sort::Bedrag => sorted.sort_by(&mut rows, |row| row["cents"].as_i64()),
        Sort::Status => sorted.sort_by(&mut rows, |row| text(row, "status")),
    }
    let facets = serde_json::Map::from_iter([
        ("status".to_owned(), status.json()),
        ("persoon".to_owned(), persoon.json()),
    ]);
    let (rows, state) = table.page(rows, &sorted, facets)?;
    let people: Vec<Value> = PEOPLE
        .iter()
        .zip(1..)
        .map(|(name, id)| json!({ "id": id, "name": name }))
        .collect();

    Ok(inertia::render(
        "Declaraties/Alle",
        props! {
            shell => shell(&variant),
            people,
            rows,
            table => state,
        },
    ))
}
