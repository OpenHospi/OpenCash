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
            "name": "Studievereniging Voorbeeld", "kvk": "12345678", "notices": "bestuur@example.org",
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
        "kostenplaatsen" => return Ok(kostenplaatsen(&variant)),
        "congressus-leden" => return Ok(congressus_leden(&variant)),
        "congressus-rollen" => return Ok(congressus_rollen(&variant)),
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
        "rekeningen" => return Ok(bankrekeningen(&variant)),
        "mollie" => return Ok(mollie(&variant)),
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

/// The real Kostenplaatsen, with Almanakcommissie owning a bank account and the subkostenplaatsen
/// on unless `?subkostenplaatsen=uit`.
fn kostenplaatsen(variant: &Variant) -> Page {
    let money = [
        (1, "1000", "Kas", None),
        (2, "1100", "Bank", None),
        (3, "1101", "Bank Almanakcommissie", Some(2)),
    ]
    .map(|(id, number, name, owner)| json!({ "id": id, "number": number, "name": name, "kostenplaatsId": owner }));
    let kostenplaatsen: Vec<Value> = super::kostenplaatsen::places()
        .into_iter()
        .map(|mut place| {
            let accounts: Vec<&Value> = money
                .iter()
                .filter(|account| account["kostenplaatsId"] == place["id"])
                .collect();
            place["accounts"] = json!(accounts);
            place
        })
        .collect();
    let (groups, next) = super::kostenplaatsen::numbering();
    let sub = |id: u32, place: u32, number: &str, name: &str, active: bool| {
        let kostenplaats = match place {
            5 => "210",
            3 => "310",
            _ => "320",
        };
        json!({ "id": id, "kostenplaatsId": place, "kostenplaats": kostenplaats, "number": number, "name": name, "active": active, "used": active })
    };

    inertia::render(
        "Settings/Kostenplaatsen",
        props! {
            shell => shell(variant),
            canViewUsers => variant.role != "kascommissie",
            kostenplaatsen,
            groups,
            next => format!("{next:03}"),
            subkostenplaatsen => json!({
                "on": variant.subkostenplaatsen != "uit",
                "list": [
                    sub(5, 5, "01", "Borrel november", true),
                    sub(6, 5, "02", "Borrel december", true),
                    sub(1, 3, "01", "Gala", true),
                    sub(2, 3, "02", "Introweek", true),
                    sub(3, 3, "03", "Kerstdiner", false),
                    sub(4, 4, "01", "Studiereis", true),
                ],
            }),
            canBook => writes(&variant.role),
            canConfigure => writes(&variant.role),
            moneyAccounts => money,
        },
    )
}

/// The real Leden uit Congressus: the members of a status (the default), none picked yet
/// (`?state=leeg`), or Congressus unreachable (`?state=fout`).
fn congressus_leden(variant: &Variant) -> Page {
    let picked = variant.state != "leeg" && variant.state != "fout";
    let members = picked.then(|| {
        json!([
            { "id": 11, "name": "Eva Visser", "email": "eva@example.org", "known": true },
            { "id": 12, "name": "Noor van Dijk", "email": "noor@example.org", "known": false },
            { "id": 13, "name": "Sem Bakker", "email": null, "known": false },
            { "id": 14, "name": "Tess de Vries", "email": "tess@example.org", "known": false },
        ])
    });

    inertia::render(
        "Settings/CongressusInvite",
        props! {
            shell => shell(variant),
            statuses => json!([{ "id": 1, "name": "Lid" }, { "id": 2, "name": "Reünist" }]),
            filters => json!([{ "id": 7, "name": "Nieuwe leden" }]),
            selection => picked.then(|| json!({ "by": "status", "id": 1 })),
            members,
            more => false,
            error => (variant.state == "fout").then_some("congressusUnreachable"),
        },
    )
}

/// Rollen uit Congressus with a mapped folder and group, four open proposals and a role whose
/// membership ended; empty (`leeg`) or with Congressus unreachable (`fout`).
fn congressus_rollen(variant: &Variant) -> Page {
    let empty = variant.state == "leeg";
    let pen = writes(&variant.role);
    let mappings = if empty {
        json!([])
    } else {
        json!([
            { "id": 1, "label": "Bestuur", "kind": "bestuur", "folder": true, "function": "Penningmeester" },
            { "id": 2, "label": "Kascommissie 26/27", "kind": "kascommissie", "folder": false, "function": null },
        ])
    };
    let proposals = if empty {
        json!([])
    } else {
        json!([
            { "id": 1, "name": "Robin de Voorzitter", "kind": "bestuur", "startsOn": "2026-09-01", "known": true, "byEmail": false },
            { "id": 2, "name": "Jip de Secretaris", "kind": "penningmeester", "startsOn": "2026-09-01", "known": true, "byEmail": true },
            { "id": 3, "name": "Tess de Vries", "kind": "bestuur", "startsOn": "2026-09-01", "known": false, "byEmail": false },
            { "id": 4, "name": "Kim van de Kascommissie", "kind": "kascommissie", "startsOn": "2026-10-01", "known": true, "byEmail": false },
        ])
    };
    let ended = if empty {
        json!([])
    } else {
        json!([{ "id": 5, "name": "Sam Oudbestuur", "kind": "bestuur", "endedOn": "2026-12-01" }])
    };
    let sources = (pen && variant.state != "fout").then(|| {
        json!({
            "groups": [{ "id": 50, "name": "Bestuur 26/27" }, { "id": 60, "name": "Kascommissie 26/27" }],
            "folders": [{ "id": 5, "name": "Bestuur" }],
        })
    });

    inertia::render(
        "Settings/CongressusRoles",
        props! {
            shell => shell(variant),
            connected => true,
            canMap => pen,
            canAppoint => pen || variant.role == "bestuur",
            mappings,
            proposals,
            ended,
            sources,
            error => (variant.state == "fout").then_some("congressusUnreachable"),
        },
    )
}

/// The real Bankrekeningen, with Almanakcommissie owning a bank account and one bank account of the
/// ledger not registered yet.
fn bankrekeningen(variant: &Variant) -> Page {
    let kostenplaatsen: Vec<Value> = super::kostenplaatsen::places()
        .into_iter()
        .filter(|place| place["active"] == true)
        .map(|place| json!({ "value": place["id"].to_string(), "number": place["number"], "name": place["name"] }))
        .collect();
    let almanak = kostenplaatsen.iter().find(|place| place["name"] == "Almanakcommissie");

    inertia::render(
        "Settings/Bankrekeningen",
        props! {
            shell => shell(variant),
            accounts => json!([
                { "id": 1, "name": "Bank", "iban": "NL05 TEST 0417 1643 00", "ledger": "1100", "kostenplaats": null, "statement": "2026-09-30" },
                { "id": 2, "name": "Bank Almanakcommissie", "iban": "NL61 TEST 0001 2345 67", "ledger": "1101", "kostenplaats": almanak, "statement": "2026-09-30" },
            ]),
            ledgerAccounts => json!([{ "value": "4", "number": "1110", "name": "Spaarrekening" }]),
            kostenplaatsen,
            canEdit => writes(&variant.role),
        },
    )
}

/// The real Koppelingen with Mollie connected: reading from the proposed start, which changes
/// until something is booked, with no single Mollie-saldo account to take (`rekening`), the
/// opening entry it proposes (`beginsaldo`), Mollie unreachable (`onbereikbaar`) and the opening
/// booked with the Congressus profile marked and automatic booking on (`geboekt`), or standing
/// still because who turned it on is no penningmeester any more (`stilgezet`), each with the
/// Mollie balance beside the books.
fn mollie(variant: &Variant) -> Page {
    let saldo = json!([
        { "value": "12", "number": "2010", "name": "Mollie-saldo" },
        { "value": "13", "number": "2011", "name": "Mollie-saldo webshop" },
    ]);
    let booked = matches!(variant.state.as_str(), "geboekt" | "stilgezet");
    let account = (variant.state != "rekening").then_some("12");
    let choices = json!({
        "proposed": "2026-09-01", "on": "2026-09-01", "account": account, "accounts": saldo, "locked": booked,
    });
    let start = json!({ "on": "2026-09-01", "account": account.map(|_| "2010 Mollie-saldo") });
    let mut setup = match variant.state.as_str() {
        "beginsaldo" => json!({
            "opening": { "state": "proposed", "on": "2026-09-01", "mollie": 48_215, "ledger": 31_000, "difference": 17_215 },
            "ledgerAccounts": [
                { "value": "3", "number": "0500", "name": "Algemene reserve" },
                { "value": "7", "number": "1230", "name": "Nog te ontvangen bedragen" },
            ],
        }),
        "onbereikbaar" => json!({ "opening": { "state": "unreachable" }, "profiles": "unreachable" }),
        "geboekt" | "stilgezet" => json!({ "profiles": [
            { "id": "pfl_Synthetic01", "name": "Synthetische webshop" },
            { "id": "pfl_Synthetic02", "name": "Synthetische ledenadministratie" },
        ] }),
        _ => json!({}),
    };
    if writes(&variant.role) {
        setup["start"] = choices;
    }

    let balance = match variant.state.as_str() {
        "onbereikbaar" => json!({ "state": "unreachable" }),
        "geboekt" => json!({ "state": "differs", "mollie": 52_410, "ledger": 51_910, "difference": 500 }),
        "beginsaldo" => json!({ "state": "agrees", "mollie": 48_215, "ledger": 48_215, "difference": 0 }),
        _ => Value::Null,
    };

    inertia::render(
        "Settings/Koppelingen",
        props! {
            shell => shell(variant),
            congressus => json!({
                "savedAt": "2026-09-02T10:00:00Z", "syncOutcome": "synced", "syncedAt": "2026-12-01T04:00:00Z",
                "syncAttemptedAt": "2026-12-01T04:00:00Z", "refused": [], "invoices": 42,
            }),
            mollie => json!({
                "organization": "Synthetische Vereniging", "connectedAt": "2026-12-01T10:00:00Z", "start": start,
                "congressusProfile": (variant.state == "geboekt").then_some("pfl_Synthetic01"),
                "balance": balance,
                "automatic": matches!(variant.state.as_str(), "geboekt" | "stilgezet").then(|| json!({
                    "by": "Sam de Penningmeester", "at": "2026-12-02T09:00:00Z", "standsStill": variant.state == "stilgezet",
                })),
            }),
            setup,
            mollieAvailable => true,
            ponto => json!({
                "organization": "Synthetische Vereniging", "connectedAt": "2026-12-01T10:00:00Z",
                "readAt": "2026-12-02T09:00:00Z", "reauthorize": false,
                "accounts": [
                    { "id": 1, "label": "…0101", "currency": "EUR", "status": "registered", "consentEndsAt": "2027-03-01T10:00:00Z", "deprecated": false, "startsOn": "2026-09-01" },
                    { "id": 2, "label": "…0202", "currency": "EUR", "status": "unregistered", "consentEndsAt": "2027-03-01T10:00:00Z", "deprecated": false, "startsOn": null },
                    { "id": 3, "label": "…0202", "currency": "GBP", "status": "notEuro", "consentEndsAt": "2027-03-01T10:00:00Z", "deprecated": false, "startsOn": null },
                    { "id": 4, "label": "MASKEDPAN", "currency": "EUR", "status": "noIban", "consentEndsAt": null, "deprecated": false, "startsOn": null },
                ],
            }),
            pontoAvailable => true,
            canEdit => writes(&variant.role),
        },
    )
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
                "rgs": row.rgs, "kind": row.kind(), "enabled": row.on == "ja", "vrijgesteld": false, "fitsSide": true,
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
