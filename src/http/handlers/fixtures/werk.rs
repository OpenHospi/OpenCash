// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The work around the books: documents, the kas, fixed assets, payments to people, the
//! beginbalans and the year end.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{
    KOSTENPLAATSEN, Variant, accounts, bank_lines, kostenplaats_ids, kostenplaatsen, numbered, shell,
    subkostenplaats_ids, writes,
};

/// Shows the inbox of documents without an entry, one with a proposed bank line, and the archive
/// of the boekjaar (docs/ARCHITECTURE.md 4.10).
pub async fn documenten(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    let receipt = |name: &str| format!("/_fixtures/bon/{name}");
    let archived = |id: u32,
                    name: &str,
                    date: &str,
                    cents: Option<i64>,
                    counterparty: &str,
                    kostenplaats: Option<&str>,
                    entry: &str| {
        json!({
            "id": id, "name": name, "file": receipt("papierhandel"), "date": date, "cents": cents,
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
            "kostenplaatsen": kostenplaats_ids(),
            "subkostenplaatsen": subkostenplaats_ids(&variant),
        })
    } else {
        Value::Null
    };
    Ok(inertia::render(
        "Documenten/Index",
        props! {
            shell => shell(&variant),
            "canBook" => penningmeester,
            boekjaren => json!([{ "id": 3, "label": "2026-2027" }, { "id": 2, "label": "2025-2026" }]),
            boekjaar => 3,
            kostenplaatsen => KOSTENPLAATSEN.map(|(number, name)| json!({ "value": number, "label": format!("{number} {name}") })),
            filters => json!({ "status": null, "kostenplaats": null, "van": null, "tot": null, "bedrag": null, "zoek": null, "tegenpartij": null }),
            inbox => json!([
                { "id": 4, "name": "bon-supermarkt.jpg", "date": "2026-10-04", "preview": receipt("supermarkt"), "file": receipt("supermarkt"),
                  "cents": 3495, "datedOn": "2026-10-04", "counterparty": "Supermarkt Fictief", "proposal": if penningmeester { json!(8) } else { Value::Null } },
                { "id": 5, "name": "factuur-zaalverhuur-2026-77.pdf", "date": "2026-09-29", "preview": receipt("papierhandel"), "file": receipt("papierhandel"),
                  "cents": 60000, "datedOn": null, "counterparty": "Zaalverhuur Voorbeeld", "proposal": null },
            ]),
            archive => json!([
                archived(1, "factuur-2026-118.pdf", "2026-10-03", Some(25400), "Drukkerij Voorbeeld", Some("Almanakcommissie"), "2026-0025"),
                archived(3, "bon-busreis-gent.pdf", "2026-09-28", Some(145000), "Touringcar Voorbeeld", Some("Reiscommissie"), "2026-0020"),
            ]),
            bank,
        },
    ))
}

/// Shows the kas: its balance in the books, the last counts, and a new kasopname that books the
/// difference with a reason.
pub async fn kas(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Fixtures/Kas",
        props! {
            shell => shell(&variant),
            "canBook" => writes(&variant.role),
            accounts => json!([{ "number": "1000", "name": "Kas", "saldo": 23050 }, { "number": "1010", "name": "Kas Activiteitencommissie", "saldo": 4520 }]),
            counts => json!([
                { "date": "2026-09-22", "account": "Kas", "counted": 21050, "difference": 2000, "reason": "Fooi borrel niet geboekt", "entry": "2026-0017" },
                { "date": "2026-08-31", "account": "Kas", "counted": 18000, "difference": 0, "reason": null, "entry": null },
            ]),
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
        .map(|&(id, name, purchased, cost, years, depreciated, kostenplaats)| {
            json!({
                "id": id, "name": name, "kind": "roerende_zaak", "purchased": purchased, "cost": cost, "years": years,
                "residual": 0, "depreciated": depreciated, "bookValue": cost - depreciated,
                "kostenplaats": numbered(kostenplaats), "account": "0100", "entry": 1,
                "ledger": {
                    "depreciated": { "href": "/_fixtures/rekening?nummer=0110", "number": "0110" },
                    "bookValue": { "href": "/_fixtures/rekening?nummer=0100", "number": "0100" },
                },
            })
        })
        .collect();
    let book_value: i64 = assets.iter().map(|asset| asset.3 - asset.5).sum();
    let preview = assets.iter().find(|asset| asset.0 == disposal.afvoeren).map(|asset| {
        let book_value = asset.3 - asset.5;
        json!({ "id": asset.0, "bookValue": book_value, "proceeds": disposal.opbrengst, "cents": disposal.opbrengst - book_value })
    });
    let can_book = writes(&variant.role);
    Ok(inertia::render(
        "VasteActiva/Index",
        props! {
            shell => shell(&variant),
            canBook => can_book,
            canConfigure => can_book,
            settings => json!({ "activeringsgrens": 45000, "afschrijvingstermijn": 5 }),
            assets => rows,
            groups => json!([{ "group": "BMva", "accounts": ["0100 Inventaris"], "register": book_value, "ledger": book_value, "matches": true }]),
            pending => json!([{ "entry": 26, "number": "2026-0026", "date": "2026-10-05", "description": "Geluidsinstallatie", "cents": 120000 }]),
            boekjaren => json!({ "list": [{ "id": 3, "label": "2026-2027" }, { "id": 2, "label": "2025-2026" }], "shown": 3 }),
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
                json!([{ "line": 1, "account": "0100 Inventaris", "date": "2026-09-01", "cost": 150000, "assets": 2 }])
            } else {
                json!([])
            },
            kostenplaatsen => kostenplaatsen(),
            assetLife => 5,
        },
    ))
}

/// Shows the year end of the boekjaar as one piece of work: the checklist, the kasopname, the
/// entries for nog te ontvangen and nog te betalen, and the jaarstukken (docs/ARCHITECTURE.md 4.9, 4.12).
pub async fn jaarafsluiting(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    let (bestemming, equity) = super::rapporten::resultaatbestemming();
    Ok(inertia::render(
        "Fixtures/Jaarafsluiting",
        props! {
            shell => shell(&variant),
            "canBook" => writes(&variant.role),
            boekjaar => json!({ "year": "2025-2026", "end": "2026-08-31", "deadline": "2027-02-28" }),
            checks => json!([
                { "key": "teVerwerken", "done": false, "count": 5, "href": "/_fixtures/te-verwerken" },
                { "key": "kas", "done": true, "href": "/_fixtures/kas" },
                { "key": "voorraad", "done": false, "href": null },
                { "key": "debiteuren", "done": false, "count": 2, "href": "/_fixtures/rekening?nummer=1200" },
                { "key": "overlopend", "done": false, "href": null },
                { "key": "afschrijvingen", "done": false, "href": "/_fixtures/vaste-activa" },
                { "key": "resultaatbestemming", "done": false, "href": "/_fixtures/rapporten/reserves" },
            ]),
            // NOTE: no specification governs this: our own design (docs/ARCHITECTURE.md 4.9). One
            // proposed straight-line depreciation entry for every asset, which the penningmeester confirms.
            depreciation => json!({ "date": "2026-08-31", "total": 57667, "lines": [
                { "asset": "Tap-installatie", "kostenplaats": "100 Algemeen", "cents": 36000 },
                { "asset": "Beamer", "kostenplaats": "310 Activiteitencommissie", "cents": 21667 },
            ], "debit": "4700 Afschrijvingen", "credit": "0100 Inventaris", "entry": null }),
            bestemming,
            equity,
            accruals => json!([
                { "kind": "ontvangen", "description": "Subsidie faculteit 2025-2026", "account": "1230 Nog te ontvangen bedragen", "cents": 75000, "entry": null },
                { "kind": "betalen", "description": "Factuur drukwerk augustus", "account": "1440 Nog te betalen kosten", "cents": 12100, "entry": "2026-0002" },
            ]),
        },
    ))
}
