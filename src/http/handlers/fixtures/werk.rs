// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The work around the books: documents, the kas, fixed assets, payments to people, the
//! beginbalans and the year end.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::documents::{ArchiveQuery, Sort, Status};
use crate::http::handlers::reports::export::Table;
use crate::http::table::{self, Dir, Facet, TableQuery};
use crate::models::KostenplaatsId;
use crate::models::Locale;

use super::{
    KOSTENPLAATSEN, Variant, accounts, bank_lines, kostenplaats_ids, kostenplaatsen, minus, numbered, shell,
    subkostenplaats_ids, total, writes,
};

/// Shows the inbox of documents without an entry, one with a proposed bank line, and the archive
/// of the boekjaar: 70 documents searched, filtered, counted, sorted and paged as the real archive
/// does (docs/ARCHITECTURE.md 4.10).
pub async fn documenten(
    Query(variant): Query<Variant>,
    Query(table): Query<TableQuery>,
    Query(query): Query<ArchiveQuery>,
) -> laravel::Result<Page> {
    let receipt = |name: &str| format!("/_fixtures/bon/{name}");
    let archived = |id: u32,
                    name: &str,
                    page: &str,
                    date: &str,
                    cents: Option<i64>,
                    counterparty: &str,
                    kostenplaats: Option<&str>,
                    entry: &str| {
        json!({
            "id": id, "name": name, "file": receipt(page), "date": date, "cents": cents,
            "counterparty": counterparty, "kostenplaats": kostenplaats.map(numbered),
            "entry": { "id": entry[5..].parse::<u32>().ok(), "number": entry },
            "kept": { "until": "2034-08-31", "by": "boekjaar" }, "current": { "until": null, "open": false },
        })
    };
    let penningmeester = writes(&variant.role);
    let bank = if penningmeester {
        let ledger: Vec<Value> = accounts(4)?
            .into_iter()
            .map(|mut account| {
                account["parked"] = json!(false);
                account
            })
            .collect();
        let mut lines = bank_lines(&ledger, &variant);
        lines.push(json!({
            "id": 8, "account": "Bank", "date": "2026-10-05", "counterparty": "Supermarkt Fictief", "iban": null,
            "description": "Supermarkt Fictief 1234", "code": null, "cents": -3495, "proposal": null, "recurring": null,
            "congressus": null, "tarieven": { "hoog": 21, "laag": 9 }, "possibleDuplicate": false,
        }));
        json!({
            "lines": lines,
            "ledgerAccounts": ledger,
            "assetSettings": { "activeringsgrens": 45000, "afschrijvingstermijn": 5 },
            "kostenplaatsen": kostenplaats_ids(),
            "subkostenplaatsen": subkostenplaats_ids(&variant),
            "relaties": [],
        })
    } else {
        Value::Null
    };
    let mut all = vec![
        archived(
            70,
            "factuur-2026-118.pdf",
            "drukkerij",
            "2026-10-03",
            Some(25400),
            "Drukkerij Voorbeeld",
            Some("Almanakcommissie"),
            "2026-0119",
        ),
        archived(
            69,
            "bon-busreis-gent.pdf",
            "papierhandel",
            "2026-09-28",
            Some(145000),
            "Touringcar Voorbeeld",
            Some("Reiscommissie"),
            "2026-0114",
        ),
    ];
    const MADE: [(&str, &str, Option<&str>); 6] = [
        ("bon-supermarkt", "Supermarkt Fictief", Some("Borrel")),
        ("factuur-brouwerij", "Brouwerij Voorbeeld", Some("Bar")),
        ("bankafschrift", "Bank Voorbeeld", None),
        ("factuur-zaalhuur", "Zaalverhuur Voorbeeld", Some("Huisvesting")),
        ("bon-lunch", "Lunchroom Fictief", Some("Bestuur")),
        ("factuur-drukwerk", "Drukkerij Voorbeeld", Some("Algemeen")),
    ];
    for n in (1..=68_u32).rev() {
        let (name, counterparty, place) = MADE[usize::try_from(n)? % MADE.len()];
        let days = (n - 1) * 3;
        let date = format!("2026-{:02}-{:02}", 1 + days / 28, 1 + days % 28);
        let entry = format!("2026-{:04}", n + 40);
        let cents = i64::from(n) * 1_250 + 495;
        // Every seventh document waits for an entry still.
        all.push(if n % 7 == 0 {
            json!({
                "id": n, "name": format!("{name}-{n}.pdf"), "file": receipt("supermarkt"), "date": date,
                "cents": null, "counterparty": counterparty, "kostenplaats": null, "entry": null, "kept": null,
                "current": { "until": null, "open": false },
            })
        } else {
            archived(
                n,
                &format!("{name}-{n}.pdf"),
                "supermarkt",
                &date,
                Some(cents),
                counterparty,
                place,
                &entry,
            )
        });
    }
    let wanted = table.search().map(str::to_lowercase);
    let mut options: Vec<KostenplaatsId> = KOSTENPLAATSEN
        .iter()
        .filter_map(|row| row.0.parse::<i64>().ok())
        .map(KostenplaatsId::from)
        .collect();
    options.push(KostenplaatsId::from(0));
    let mut kostenplaats = Facet::new(query.kostenplaats, options);
    let mut status = Facet::of(query.status);
    let mut archive = Vec::new();
    for row in all {
        let text = |key: &str| row[key].as_str().unwrap_or_default().to_lowercase();
        let date = text("date");
        if query.van.is_some_and(|van| date < van.to_string())
            || query.tot.is_some_and(|tot| date > tot.to_string())
            || query.bedrag.is_some_and(|cents| row["cents"].as_i64() != Some(cents))
            || wanted
                .as_deref()
                .is_some_and(|wanted| !text("name").contains(wanted) && !text("counterparty").contains(wanted))
        {
            continue;
        }
        let state = [if row["entry"].is_null() {
            Status::Los
        } else {
            Status::Gekoppeld
        }];
        let number = row["kostenplaats"]
            .as_str()
            .and_then(|label| label.split(' ').next())
            .and_then(|number| number.parse::<i64>().ok())
            .unwrap_or(0);
        let places = [KostenplaatsId::from(number)];
        let keeps = [status.keeps(&state), kostenplaats.keeps(&places)];
        if table::others(&keeps, 0) {
            status.count(&state);
        }
        if table::others(&keeps, 1) {
            kostenplaats.count(&places);
        }
        if keeps.iter().all(|keeps| *keeps) {
            archive.push(row);
        }
    }
    let sorted = table.sorted(query.sort, Dir::Desc);
    let text = |row: &Value, key: &str| row[key].as_str().unwrap_or_default().to_lowercase();
    match sorted.column {
        Sort::Datum => sorted.sort_by(&mut archive, |row| text(row, "date")),
        Sort::Naam => sorted.sort_by(&mut archive, |row| text(row, "name")),
        Sort::Kostenplaats => sorted.sort_by(&mut archive, |row| row["kostenplaats"].as_str().map(str::to_owned)),
        Sort::Bedrag => sorted.sort_by(&mut archive, |row| row["cents"].as_i64()),
    }
    let facets = serde_json::Map::from_iter([
        ("status".to_owned(), status.json()),
        ("kostenplaats".to_owned(), kostenplaats.json()),
    ]);
    let (archive, state) = table.page(archive, &sorted, facets)?;
    Ok(inertia::render(
        "Documenten/Index",
        props! {
            shell => shell(&variant),
            "canBook" => penningmeester,
            kostenplaatsen => KOSTENPLAATSEN.map(|(number, name)| json!({ "value": number, "label": format!("{number} {name}") })),
            inbox => json!([
                { "id": 4, "name": "bon-supermarkt.jpg", "date": "2026-10-04", "pages": [receipt("supermarkt")], "file": receipt("supermarkt"),
                  "cents": 3495, "datedOn": "2026-10-04", "counterparty": "Supermarkt Fictief", "proposal": if penningmeester { json!(8) } else { Value::Null } },
                { "id": 5, "name": "factuur-zaalverhuur-2026-77.pdf", "date": "2026-09-29", "pages": [receipt("zaalverhuur")], "file": receipt("zaalverhuur"),
                  "cents": 60000, "datedOn": null, "counterparty": "Zaalverhuur Voorbeeld", "proposal": null },
            ]),
            archive,
            table => state,
            range => json!({ "van": query.van, "tot": query.tot, "bedrag": query.bedrag }),
            bank,
        },
    ))
}

/// Picks the kas and the counted amount whose difference the kas page previews.
#[laravel::query]
pub struct KasPreview {
    rekening: Option<u32>,
    geteld: Option<i64>,
}

/// Shows the kas: each kas with its saldo in the books, the counts, and the difference of a count
/// being typed.
pub async fn kas(Query(variant): Query<Variant>, Query(preview): Query<KasPreview>) -> laravel::Result<Page> {
    const KASSEN: [(u32, &str, &str, i64); 2] = [
        (1, "1000", "Kas", 23050),
        (2, "1010", "Kas Activiteitencommissie", 4520),
    ];
    let difference = match (preview.rekening, preview.geteld.filter(|cents| *cents >= 0)) {
        (Some(id), Some(counted)) => match KASSEN.iter().find(|kas| kas.0 == id) {
            Some(kas) => Some(minus(counted, kas.3)?),
            None => None,
        },
        _ => None,
    };
    Ok(inertia::render(
        "Kas/Index",
        props! {
            shell => shell(&variant),
            "canBook" => writes(&variant.role),
            accounts => KASSEN.map(|(id, number, name, saldo)| json!({ "id": id, "number": number, "name": name, "saldo": saldo })),
            counts => json!([
                { "id": 2, "date": "2026-09-22", "account": "Kas", "counted": 21050, "difference": 2000, "reason": "Fooi borrel niet geboekt", "entry": { "id": 17, "number": "2026-0017" } },
                { "id": 1, "date": "2026-08-31", "account": "Kas", "counted": 18000, "difference": 0, "reason": null, "entry": null },
            ]),
            difference,
        },
    ))
}

/// Asks the gain or loss of disposing of an asset: its id and the proceeds in cents.
#[laravel::query]
pub struct Disposal {
    #[default]
    afvoeren: u32,
    #[default]
    opbrengst: i64,
}

/// Shows the register of fixed assets, each made from a booking line on an asset account, with the
/// depreciation and book value the server computes; the total meets the balance account
/// (docs/ARCHITECTURE.md 4.9).
pub async fn vaste_activa(Query(disposal): Query<Disposal>, Query(variant): Query<Variant>) -> laravel::Result<Page> {
    // Id, name, purchase date, cost, years, depreciated and kostenplaats; each made of the beginbalans.
    let assets = [
        (1, "Tap-installatie", "2024-09-15", 180000, 5, 72000, "Algemeen"),
        (2, "Beamer", "2025-02-01", 65000, 3, 23000, "Activiteitencommissie"),
    ];
    let rows: Vec<Value> = assets
        .iter()
        .map(|&(id, name, purchased, cost, years, depreciated, kostenplaats)| -> laravel::Result<Value> {
            Ok(json!({
                "id": id, "name": name, "kind": "roerende_zaak", "purchased": purchased, "cost": cost, "years": years,
                "residual": 0, "depreciated": depreciated, "bookValue": minus(cost, depreciated)?,
                "kostenplaats": numbered(kostenplaats), "account": "0100", "entry": 1,
                "ledger": {
                    "depreciated": { "href": "/_fixtures/rekening?nummer=0110", "number": "0110" },
                    "bookValue": { "href": "/_fixtures/rekening?nummer=0100", "number": "0100" },
                },
            }))
        })
        .collect::<laravel::Result<_>>()?;
    let book_value = minus(
        total(assets.iter().map(|asset| asset.3))?,
        total(assets.iter().map(|asset| asset.5))?,
    )?;
    let preview = match assets.iter().find(|asset| asset.0 == disposal.afvoeren) {
        Some(asset) => {
            let book_value = minus(asset.3, asset.5)?;
            let cents = minus(disposal.opbrengst, book_value)?;
            Some(json!({ "id": asset.0, "bookValue": book_value, "proceeds": disposal.opbrengst, "cents": cents }))
        }
        None => None,
    };
    let can_book = writes(&variant.role);
    Ok(inertia::render(
        "VasteActiva/Index",
        props! {
            shell => shell(&variant),
            canBook => can_book,
            canConfigure => can_book,
            settings => json!({ "activeringsgrens": 45000, "afschrijvingstermijn": 5 }),
            assets => rows,
            groups => json!([{ "group": "BMva", "accounts": ["0100 Inventaris"], "register": book_value, "ledger": book_value, "matches": true, "difference": 0, "explained": false }]),
            pending => json!([
                { "line": 61, "plichtig": true, "btw": 25200, "entry": 26, "number": "2026-0026", "date": "2026-10-05", "description": "Geluidsinstallatie", "account": "0100", "cents": 120000, "opening": false },
                { "line": 64, "plichtig": true, "btw": 4200, "entry": 27, "number": "2026-0027", "date": "2026-10-09", "description": "Statafels", "account": "0100", "cents": 20000, "opening": false },
            ]),
            depreciation => json!({
                "boekjaar": 3, "label": "2026-2027", "date": "2027-08-31", "open": true,
                "lines": [
                    { "asset": "Tap-installatie", "kostenplaats": numbered("Algemeen"), "cents": 36000 },
                    { "asset": "Beamer", "kostenplaats": numbered("Activiteitencommissie"), "cents": 21667 },
                ],
                "total": 57667, "booked": null,
            }),
            accounts => if can_book { json!([{ "value": "1100", "label": "1100 Bank" }, { "value": "1000", "label": "1000 Kas" }]) } else { json!([]) },
            disposal => preview,
            kostenplaatsen => kostenplaats_ids(),
        },
    ))
}

/// Shows the register of payments to people of 2026 with its year overview per person against the
/// limits of the vrijwilligersregeling (Wet LB 1964 art. 2 lid 6; docs/ARCHITECTURE.md 6.1).
pub async fn personen(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    let payment = |id: i64,
                   recipient: &str,
                   ontvanger: i64,
                   date: &str,
                   cents: i64,
                   months: (&str, &str),
                   kind: &str,
                   counted: bool| json!({ "id": id, "recipient": recipient, "ontvanger": ontvanger, "date": date, "cents": cents, "firstMonth": months.0, "lastMonth": months.1, "kind": kind, "minutes": null, "counted": counted });
    Ok(inertia::render(
        "BetalingenAanPersonen/Index",
        props! {
            shell => shell(&variant),
            "canEdit" => writes(&variant.role),
            year => 2026,
            years => json!([2026, 2025]),
            limits => json!({
                "grenzen": { "month": 22000, "year": 220000, "source": "Wet LB 1964 art. 2 lid 6" },
                "uurnorm": { "adult": 575, "young": 340, "source": "Belastingdienst, vrijwilligersregeling" },
            }),
            regeling => json!({ "grond": "geen_vpb", "inhoudingsplichtig": false }),
            "notEligible" => false,
            people => json!([
                { "id": 1, "name": "Noor Jansen", "adult": true, "total": 182000, "percent": 83, "status": "near" },
                { "id": 2, "name": "Robin de Voorzitter", "adult": true, "total": 90000, "percent": 41, "status": "within" },
                { "id": 3, "name": "Eva Visser", "adult": false, "total": 24000, "percent": 11, "status": "overMonth" },
            ]),
            payments => json!([
                payment(1, "Noor Jansen", 1, "2026-10-01", 22000, ("2026-09-01", "2026-09-01"), "vrijwilligersvergoeding", true),
                payment(2, "Lars de Boer", 4, "2026-09-30", 4500, ("2026-09-01", "2026-09-01"), "kostenvergoeding", false),
                payment(3, "Robin de Voorzitter", 2, "2026-09-30", 30000, ("2026-07-01", "2026-09-01"), "vacatiegeld", true),
            ]),
            ubd => Value::Null,
            members => json!([]),
            ontvangers => json!([]),
        },
    ))
}

/// Shows the beginbalans of the first boekjaar as posted, with the fixed assets made of its line on
/// Inventaris; `?state=invoer` shows the form before it is posted.
pub async fn beginbalans(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    let entering = variant.state == "invoer" && writes(&variant.role);
    let saldo = |account: u32, number: &str, name: &str, kind: &str, cents: i64| {
        json!({
            "account": account, "number": number, "name": name, "kind": kind,
            "credit": matches!(kind, "eigenVermogen" | "schuld"), "cents": cents,
        })
    };
    let posted = !entering;
    Ok(inertia::render(
        "Beginbalans/Show",
        props! {
            shell => shell(&variant),
            boekjaar => json!({ "id": 3, "label": "2026-2027", "date": "2026-09-01" }),
            entry => posted.then(|| json!({ "id": 1, "number": "2026-0001" })),
            canEnter => entering,
            canImportXaf => entering,
            xaf => Value::Null,
            canAddDocument => posted && writes(&variant.role),
            documents => json!([]),
            // The debit total of the posted saldi below, which equals their credit total.
            total => posted.then_some(1_103_617),
            saldi => json!([
                saldo(1, "0100", "Inventaris", "bezitting", 150000),
                saldo(10, "1000", "Kas", "bezitting", 18000),
                saldo(11, "1100", "Bank", "bezitting", 905617),
                saldo(14, "1200", "Debiteuren", "bezitting", 30000),
                saldo(3, "0500", "Algemene reserve", "eigenVermogen", 500000),
                saldo(4, "0510", "Bestemmingsreserve lustrum", "eigenVermogen", 300000),
                saldo(5, "0520", "Reserve nieuwe tap", "eigenVermogen", 250000),
                saldo(6, "0530", "Reserve jubileumboek", "eigenVermogen", 50000),
                saldo(22, "1410", "Te betalen declaraties", "schuld", 3617),
            ]),
            assetLines => if posted {
                json!([{ "line": 1, "account": "0100 Inventaris", "date": "2026-09-01", "cost": 150000, "assets": 2, "plichtig": false, "btw": null }])
            } else {
                json!([])
            },
            kostenplaatsen => kostenplaatsen(),
            assetLife => 5,
        },
    ))
}

/// The real Jaarafsluiting of 2025-2026, chosen in the boekjaar menu while it is still open: the
/// cash count ticked, seven bank lines waiting, and the proposed resultaatbestemming with an
/// addition to the lustrum reserve and a withdrawal from the reserve for the new tap.
pub async fn jaarafsluiting(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    let mut shell = shell(&variant);
    if let Some(boekjaar) = shell.get_mut("boekjaar").filter(|boekjaar| !boekjaar.is_null()) {
        boekjaar["shown"] = json!(2);
        boekjaar["list"][1]["closed"] = json!(false);
    }
    let items = [
        ("kasopname", true),
        ("voorraadtelling", false),
        ("debiteuren", false),
        ("overlopende_posten", false),
        ("afschrijvingen", false),
        ("resultaatbestemming", false),
    ];
    let open = items.iter().filter(|item| !item.1).count();
    Ok(inertia::render(
        "Jaarafsluiting/Show",
        props! {
            shell => shell,
            boekjaar => json!({ "id": 2, "label": "2025-2026", "end": "2026-08-31", "state": "open" }),
            checklist => json!({
                "items": items.map(|(item, ticked)| json!({ "item": item, "ticked": ticked })),
                "teVerwerken": 7,
                "debiteuren": 13210,
            }),
            kassen => json!([
                { "name": "Kas", "lastCount": "2026-08-31" },
                { "name": "Kas Activiteitencommissie", "lastCount": null },
            ]),
            open,
            term => json!({ "months": 6, "due": "2027-02-28", "extension": null }),
            grondslagen => Table::new(Locale::Nl, "grondslagen", String::new())?.text("grondslagenDefault")?,
            bestemming => json!({
                "result": 95000,
                "lines": [
                    { "account": 4, "name": "0510 Bestemmingsreserve lustrum", "added": 250000, "withdrawn": 0 },
                    { "account": 5, "name": "0520 Reserve nieuwe tap", "added": 0, "withdrawn": 250000 },
                ],
                "restTo": "0500 Algemene reserve",
                "entry": null,
            }),
            canEdit => writes(&variant.role),
        },
    ))
}
