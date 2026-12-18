// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The vereniging's settings and the signed-in person's own.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{Variant, chart, shell, writes};

/// Picks the budget version shown under Begroting; empty is the current one.
#[laravel::query]
pub struct BudgetVersion {
    #[default]
    versie: String,
}

/// The vereniging's settings, one section at a time.
pub async fn vereniging(
    Params(section): Params<Option<String>>,
    Query(budget): Query<BudgetVersion>,
    Query(variant): Query<Variant>,
) -> laravel::Result<Page> {
    let section = section.unwrap_or_else(|| "vereniging".into());
    let data = match section.as_str() {
        "vereniging" => json!({
            "name": "Studievereniging Voorbeeld", "kvk": "12345678",
            "link": "opencash.nl/v/sv-voorbeeld", "notices": "bestuur@example.org",
        }),
        "gebruikers" => json!({
            "people": [
                { "name": "Sam de Penningmeester", "email": "penningmeester@example.org", "role": "penningmeester", "mayBook": true },
                { "name": "Robin de Voorzitter", "email": "voorzitter@example.org", "role": "bestuur", "mayBook": false },
                { "name": "Jip de Secretaris", "email": "secretaris@example.org", "role": "bestuur", "mayBook": true },
                { "name": "Eva Visser", "email": "eva@example.org", "role": "declaratieIndiener" },
                { "name": "Noa de Aspirant", "email": "aspirant@example.org", "role": "aspirant" },
                { "name": "Kim van de Kascommissie", "email": "kascommissie@example.org", "role": "kascommissie" },
            ],
        }),
        "rekeningschema" => {
            let accounts: Vec<Value> = chart()?
                .into_iter()
                .map(|row| json!({ "number": row.number, "name": row.name, "rgs": row.rgs, "kind": row.kind(), "on": row.on == "ja" }))
                .collect();
            json!({ "accounts": accounts })
        }
        "kostenplaatsen" => {
            let (groups, next) = super::kostenplaatsen::numbering();
            json!({
            "kostenplaatsen": super::kostenplaatsen::places(),
            "groups": groups,
            "next": format!("{next:03}"),
            "canManage": writes(&variant.role),
            "subkostenplaatsen": {
                "on": variant.subkostenplaatsen != "uit",
                "list": [
                    { "id": 5, "kostenplaats": "210", "number": "01", "name": "Borrel november", "active": true, "used": true },
                    { "id": 6, "kostenplaats": "210", "number": "02", "name": "Borrel december", "active": true, "used": true },
                    { "id": 1, "kostenplaats": "310", "number": "01", "name": "Gala", "active": true, "used": true },
                    { "id": 2, "kostenplaats": "310", "number": "02", "name": "Introweek", "active": true, "used": true },
                    { "id": 3, "kostenplaats": "310", "number": "03", "name": "Kerstdiner", "active": false, "used": false },
                    { "id": 4, "kostenplaats": "320", "number": "01", "name": "Studiereis", "active": true, "used": true },
                ],
            },
            })
        }
        "begroting" => {
            let versions = super::kostenplaatsen::VERSIONS;
            let current = versions[versions.len() - 1].0;
            let version = versions.iter().find(|v| v.0 == budget.versie).map_or(current, |v| v.0);
            let (rows, onvoorzien) = super::kostenplaatsen::budget_rows(version);
            json!({
                "boekjaar": "2026-2027", "kostenplaatsen": rows, "onvoorzien": onvoorzien, "version": version,
                "versions": versions.iter().map(|&(key, name, decided)| json!({ "key": key, "name": name, "decided": decided, "current": key == current })).collect::<Vec<_>>(),
                "editable": writes(&variant.role) && version == current,
            })
        }
        "boekjaren" => json!({ "boekjaren": [
            { "year": "2026-2027", "from": "2026-09-01", "to": "2027-08-31", "status": "open" },
            { "year": "2025-2026", "from": "2025-09-01", "to": "2026-08-31", "status": "afgesloten" },
            { "year": "2024-2025", "from": "2024-09-01", "to": "2025-08-31", "status": "vastgesteld", "alv": "2025-10-14" },
        ] }),
        "btw" => json!({ "liable": true, "period": "kwartaal" }),
        "rekeningen" => json!({ "accounts": [
            { "name": "Bank", "iban": "NL05 TEST 0417 1643 00", "ledger": "1100", "kostenplaats": null, "statement": "2026-09-30" },
            { "name": "Bank Almanakcommissie", "iban": "NL61 TEST 0001 2345 67", "ledger": "1101", "kostenplaats": "Almanakcommissie", "statement": "2026-09-30" },
            { "name": "Kas", "iban": null, "ledger": "1000", "kostenplaats": null, "statement": null },
        ] }),
        "inloggen" => json!({
            "issuer": "https://login.example.org", "domains": [{ "name": "sv-voorbeeld.example.org", "verified": true }, { "name": "example.org", "verified": false }],
            "securityKey": true,
        }),
        "koppelingen" => json!({
            "congressus": {
                "issuer": true,
                "apiKey": if variant.state == "geen-sleutel" { Value::Null } else { json!({ "stored": "2026-09-02", "expires": "2027-09-02" }) },
                "groups": [
                    { "group": "Bestuur 2026-2027", "role": "bestuur" },
                    { "group": "Kascommissie 2026", "role": "kascommissie" },
                ],
            },
            "mollie": { "connected": variant.state == "mollie" },
        }),
        "bestuur" => json!({
            "periods": [
                { "name": "Bestuur 2026-2027", "from": "2026-09-01", "to": null, "current": true },
                { "name": "Bestuur 2025-2026", "from": "2025-09-01", "to": "2026-08-31", "current": false, "access": "2026-12-31" },
            ],
            "checks": [true, true, true, false, false, true, false, false, false],
        }),
        "export" => json!({
            "export": match variant.state.as_str() {
                "klaar" => json!({ "status": "ready", "date": "2026-12-16", "boekjaar": "2025-2026" }),
                "bezig" => json!({ "status": "preparing", "boekjaar": "2025-2026" }),
                _ => Value::Null,
            },
            "boekjaren": ["2026-2027", "2025-2026", "2024-2025"],
        }),
        _ => return Err(laravel::abort(404)),
    };
    Ok(inertia::render(
        "Fixtures/Instellingen",
        props! { shell => shell(&variant), "canEdit" => matches!(variant.role.as_str(), "" | "penningmeester" | "bestuur"), section, data },
    ))
}

/// The signed-in person's own settings, one section at a time.
pub async fn account(Params(section): Params<Option<String>>, Query(variant): Query<Variant>) -> laravel::Result<Page> {
    let section = section.unwrap_or_else(|| "profiel".into());
    let data = match section.as_str() {
        "profiel" => json!({ "name": "Sam de Penningmeester", "email": "penningmeester@example.org" }),
        "passkeys" => json!({ "passkeys": [
            { "id": 1, "name": "iCloud-sleutelhanger", "created": "2026-09-02", "used": "2026-10-03", "backedUp": true, "deviceBound": false },
            { "id": 2, "name": "Laptop", "created": "2026-10-01", "used": null, "backedUp": false, "deviceBound": false },
            { "id": 3, "name": "YubiKey 5C", "created": "2026-09-02", "used": "2026-09-15", "backedUp": false, "deviceBound": true },
            { "id": 4, "name": "Wachtwoordmanager op de laptop van het bestuur", "created": "2026-11-20", "used": "2026-12-01", "backedUp": false, "deviceBound": false },
        ] }),
        "herstelcodes" => json!({ "left": 8, "total": 10 }),
        "weergave" | "sessies" => json!({}),
        _ => return Err(laravel::abort(404)),
    };
    Ok(inertia::render(
        "Fixtures/Account",
        props! { shell => shell(&variant), section, data },
    ))
}

/// The real Rekeningschema with a move to a later RGS release waiting: a split code and a code
/// without a mapping, both open, or chosen with `?state=bevestigd`.
pub async fn rekeningschema(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    let accounts: Vec<Value> = chart()?
        .into_iter()
        .enumerate()
        .map(|(id, row)| {
            json!({
                "id": id + 1, "number": row.number, "name": row.name, "nameNl": row.name, "nameEn": row.name,
                "rgs": row.rgs, "kind": row.kind(), "enabled": row.on == "ja", "fitsSide": true,
            })
        })
        .collect();
    let rubriek: Vec<&str> = include_str!("../../../../database/rgs/rgs-3.9.csv")
        .lines()
        .filter(|line| line.starts_with("WBed") && line.ends_with(",t"))
        .filter_map(|line| line.split(',').next())
        .collect();
    let confirmed = variant.state == "bevestigd";
    let rgs_move = json!({
        "version": "3.10",
        "confirmed": confirmed,
        "choices": [
            { "id": 46, "number": "4200", "name": "Huur verenigingsruimte", "rgs": "WBedHuiBeh",
              "options": ["WBedHuiBeh", "WBedHuiLee"], "chosen": confirmed.then_some("WBedHuiBeh") },
            { "id": 47, "number": "4290", "name": "Overige huisvestingskosten", "rgs": "WBedHuiOhvOhv",
              "options": rubriek, "chosen": confirmed.then_some("WBedHuiOnt") },
        ],
    });

    Ok(inertia::render(
        "Settings/Rekeningschema",
        props! {
            shell => shell(&variant),
            accounts,
            numberLength => 4,
            rgsCodes => inertia::optional(async move || rubriek.clone()),
            rgsMove => rgs_move,
            canEdit => writes(&variant.role),
        },
    ))
}
