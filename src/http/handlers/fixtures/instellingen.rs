// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The vereniging's settings and the signed-in person's own.

use std::collections::{BTreeMap, HashMap};

use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{Variant, chart, shell, writes};

/// Picks the budget version shown under Begroting by its id; none is the latest.
#[laravel::query]
pub struct BudgetVersion {
    versie: Option<i64>,
}

/// The vereniging's settings, one section at a time, each the real page.
pub async fn vereniging(
    Params(section): Params<Option<String>>,
    Query(budget): Query<BudgetVersion>,
    Query(variant): Query<Variant>,
) -> laravel::Result<Page> {
    let section = section.unwrap_or_else(|| "vereniging".into());
    Ok(match section.as_str() {
        // `?state=zonder-kvk` without a number, `kvk-opgezocht` with a looked-up one,
        // `kvk-aangevraagd` with an open request and `kvk-afgewezen` after a rejection (#1205).
        "vereniging" => {
            let bestuur = matches!(variant.role.as_str(), "" | "penningmeester" | "bestuur");
            let without = variant.state.starts_with("kvk-") || variant.state == "zonder-kvk";
            let state = variant.state.as_str();
            inertia::render(
                "Settings/Vereniging",
                props! {
                    shell => shell(&variant),
                    name => "Studievereniging Voorbeeld",
                    kvk => (!without).then_some("12345678"),
                    notices => "bestuur@example.org",
                    canEdit => bestuur,
                    canAskKvk => bestuur && without && state != "kvk-aangevraagd",
                    kvkLookedUp => (state == "kvk-opgezocht").then(|| json!({ "number": "90000001", "check": "passed", "name": "Studievereniging Voorbeeld Utrecht", "city": "Utrecht" })),
                    kvkAsked => (state == "kvk-aangevraagd").then(|| json!({ "number": "90000001" })),
                    kvkRejected => (state == "kvk-afgewezen").then(|| json!({ "number": "90000001", "reason": "Het nummer hoort bij een stichting." })),
                    logo => json!({ "url": "/icon-192.png", "decision": "approved", "reason": null }),
                    canUpload => bestuur,
                },
            )
        }
        "gebruikers" => users(&variant),
        "kostenplaatsen" => kostenplaatsen(&variant),
        "begroting" => begroting(budget.versie, &variant)?,
        "boekjaren" => boekjaren(&variant),
        "btw" => btw(&variant),
        "rekeningen" => bankrekeningen(&variant),
        "mollie" => mollie(&variant),
        "inloggen" => inloggen(&variant),
        "koppelingen" => koppelingen(&variant),
        "ponto" => ponto(&variant),
        "congressus" => congressus(&variant),
        "recommand" => recommand(&variant),
        "mcp" => mcp(&variant),
        "export" => export(&variant),
        "declaraties" => inertia::render(
            "Settings/Declaraties",
            props! {
                shell => shell(&variant),
                canViewUsers => variant.role != "kascommissie",
                canConfigure => writes(&variant.role),
                deadlineDays => 90,
            },
        ),
        _ => return Err(laravel::abort(404)),
    })
}

/// The real Gebruikers en rollen: the penningmeester changes roles and booking rights, the bestuur
/// proposes, every other role reads.
fn users(variant: &Variant) -> Page {
    let books = writes(&variant.role);
    // The only penningmeester, the signed-in user, has no revoke on their own row.
    let person = |id: u32, name: &str, email: &str, role: &str, may_book: bool| {
        json!({
            "id": id, "name": name, "email": email, "role": role, "mayBook": may_book,
            "appointedOn": (role == "kascommissie").then_some("2026-06-24"), "proposedBy": null,
            "invited": false, "resend": false, "passkey": true, "resetProposedBy": null, "handoverTo": null,
            "canRevoke": books && role != "declaratieIndiener" && role != "penningmeester",
        })
    };
    let people = [
        person(
            1,
            "Sam de Penningmeester",
            "penningmeester@example.org",
            "penningmeester",
            true,
        ),
        person(2, "Robin de Voorzitter", "voorzitter@example.org", "bestuur", false),
        person(3, "Jip de Secretaris", "secretaris@example.org", "bestuur", true),
        person(4, "Noa de Aspirant", "aspirant@example.org", "aspirant", false),
        person(
            5,
            "Kim van de Kascommissie",
            "kascommissie@example.org",
            "kascommissie",
            false,
        ),
        person(6, "Eva Visser", "eva@example.org", "declaratieIndiener", false),
    ];
    let bestuur = variant.role == "bestuur";
    let invites: &[&str] = if books || bestuur {
        &["bestuur", "aspirant", "kascommissie", "declaratieIndiener"]
    } else {
        &[]
    };
    inertia::render(
        "Settings/Users",
        props! {
            shell => shell(variant),
            people,
            invites,
            me => 1,
            can => json!({ "change": books, "propose": books || bestuur, "book": books }),
            startSkipped => false,
            list => invites.contains(&"declaratieIndiener"),
            tooFew => false,
            openWork => super::open_work(&variant.role, false),
        },
    )
}

/// The real Begroting: the adopted Begroting and the Herbegroting the penningmeester still edits, or
/// adopted too with `?state=vastgesteld`, so a new version may start.
fn begroting(versie: Option<i64>, variant: &Variant) -> laravel::Result<Page> {
    let adopted = variant.state == "vastgesteld";
    let versions = [
        json!({ "id": 1, "name": "Begroting", "adoptedOn": "2026-06-10" }),
        json!({ "id": 2, "name": "Herbegroting", "adoptedOn": adopted.then_some("2027-02-11") }),
    ];
    let shown = versie.filter(|id| (1..=2).contains(id)).unwrap_or(2);
    let (kostenplaatsen, onvoorzien) =
        super::kostenplaatsen::budget_rows(if shown == 1 { "begroting" } else { "herbegroting" })?;
    let configures = writes(&variant.role);
    Ok(inertia::render(
        "Settings/Begroting",
        props! {
            shell => shell(variant),
            canViewUsers => variant.role != "kascommissie",
            versions,
            shown,
            kostenplaatsen,
            reserves => [json!({ "id": 21, "number": "0510", "name": "Bestemmingsreserve lustrum", "toevoeging": 150000, "onttrekking": 0 })],
            onvoorzien,
            canConfigure => configures,
            warningPercent => 80,
            bufferFloor => 500000,
            editable => configures && shown == 2 && !adopted,
            canAdd => configures && adopted,
        },
    ))
}

/// The real Boekjaren: the open boekjaar, one closed and one the ALV adopted.
fn boekjaren(variant: &Variant) -> Page {
    let boekjaar = |id: u32, label: &str, from: &str, to: &str, state: &str, alv: Option<&str>| json!({ "id": id, "label": label, "from": from, "to": to, "state": state, "alv": alv, "first": id == 1 });
    inertia::render(
        "Settings/Boekjaren",
        props! {
            shell => shell(variant),
            boekjaren => [
                boekjaar(3, "2026-2027", "2026-09-01", "2027-08-31", "open", None),
                boekjaar(2, "2025-2026", "2025-09-01", "2026-08-31", "afgesloten", None),
                boekjaar(1, "2024-2025", "2024-09-01", "2025-08-31", "vastgesteld", Some("2025-10-14")),
            ],
            next => json!({ "from": "2027-09-01", "to": "2028-08-31" }),
            rgs => Value::Null,
            canEdit => writes(&variant.role),
        },
    )
}

/// The real Btw: btw-plichtig since 1 September 2024, with a btw-id.
fn btw(variant: &Variant) -> Page {
    inertia::render(
        "Settings/Btw",
        props! {
            shell => shell(variant),
            statuses => [json!({ "ingangsdatum": "2024-09-01", "status": "btw_plichtig" })],
            switches => json!({ "vpbPlichtig": false, "voorraad": false, "boekverkoop": false }),
            btwId => "NL000099998B57",
            omzetbelastingnummer => Value::Null,
            ondernemer => true,
            canEdit => writes(&variant.role),
        },
    )
}

/// The real Inloggen: without an issuer by default, `?state=congressus` with a tested Congressus
/// issuer and its members, `?state=microsoft` with a Microsoft issuer, a verified domain whose switch
/// is on and one waiting for its DNS record, `?state=ongetest` with an untested Google issuer.
fn inloggen(variant: &Variant) -> Page {
    let (issuer, members, domains) = match variant.state.as_str() {
        "congressus" => (
            json!({ "provider": "congressus", "issuer": "https://www.sv-voorbeeld.example.org", "clientId": "opencash-voorbeeld",
                "prefillIban": true, "refreshTokens": true, "confirmed": true, "vouchesEmail": false }),
            json!({ "key": true, "signIn": true, "users": 187 }),
            Vec::new(),
        ),
        "microsoft" => (
            json!({ "provider": "microsoft", "issuer": "https://login.microsoftonline.com/00000000-0000-4000-8000-000000000001/v2.0",
                "clientId": "00000000-0000-4000-8000-000000000002", "prefillIban": false, "refreshTokens": true,
                "confirmed": true, "vouchesEmail": true }),
            Value::Null,
            vec![
                json!({ "id": 1, "domain": "sv-voorbeeld.example.org", "verified": true, "recordName": "_opencash.sv-voorbeeld.example.org", "recordValue": "opencash-domain-verification=synthetic1", "membersSignIn": true }),
                json!({ "id": 2, "domain": "leden.example.org", "verified": false, "recordName": "_opencash.leden.example.org", "recordValue": "opencash-domain-verification=synthetic2", "membersSignIn": false }),
            ],
        ),
        // The Congressus sign-in without the members' sync (no API key yet).
        "congressus-zonder-sync" => (
            json!({ "provider": "congressus", "issuer": "https://www.sv-voorbeeld.example.org", "clientId": "opencash-voorbeeld",
                "prefillIban": false, "refreshTokens": true, "confirmed": true, "vouchesEmail": false }),
            json!({ "key": false, "signIn": false, "users": 0 }),
            Vec::new(),
        ),
        // A Microsoft issuer whose verified domain has the switch off, so only invited people sign in.
        "microsoft-domein-uit" => (
            json!({ "provider": "microsoft", "issuer": "https://login.microsoftonline.com/00000000-0000-4000-8000-000000000001/v2.0",
                "clientId": "00000000-0000-4000-8000-000000000002", "prefillIban": false, "refreshTokens": true,
                "confirmed": true, "vouchesEmail": true }),
            Value::Null,
            vec![
                json!({ "id": 1, "domain": "sv-voorbeeld.example.org", "verified": true, "recordName": "_opencash.sv-voorbeeld.example.org", "recordValue": "opencash-domain-verification=synthetic1", "membersSignIn": false }),
            ],
        ),
        "google" => (
            json!({ "provider": "google", "issuer": "https://accounts.google.com", "clientId": "opencash-voorbeeld.apps.example.org",
                "prefillIban": false, "refreshTokens": true, "confirmed": true, "vouchesEmail": true }),
            Value::Null,
            Vec::new(),
        ),
        "generic-ongetest" => (
            json!({ "provider": "generic", "issuer": "https://id.sv-voorbeeld.example.org", "clientId": "opencash",
                "prefillIban": false, "refreshTokens": null, "confirmed": false, "vouchesEmail": null }),
            Value::Null,
            Vec::new(),
        ),
        "generic" => (
            json!({ "provider": "generic", "issuer": "https://id.sv-voorbeeld.example.org", "clientId": "opencash",
                "prefillIban": false, "refreshTokens": true, "confirmed": true, "vouchesEmail": true }),
            Value::Null,
            vec![
                json!({ "id": 1, "domain": "sv-voorbeeld.example.org", "verified": true, "recordName": "_opencash.sv-voorbeeld.example.org", "recordValue": "opencash-domain-verification=synthetic1", "membersSignIn": true }),
            ],
        ),
        "ongetest" => (
            json!({ "provider": "google", "issuer": "https://accounts.google.com", "clientId": "opencash-voorbeeld.apps.example.org",
                "prefillIban": false, "refreshTokens": null, "confirmed": false, "vouchesEmail": null }),
            Value::Null,
            Vec::new(),
        ),
        _ => (Value::Null, Value::Null, Vec::new()),
    };
    // After a working test sign-in the penningmeester's own account is linked to the issuer.
    let linked = issuer["confirmed"] == true;
    inertia::render(
        "Settings/Inloggen",
        props! {
            shell => shell(variant),
            issuer => issuer,
            members => members,
            domains => domains,
            redirectUri => "https://opencash.example.org/sign-in/issuer/callback",
            canEdit => writes(&variant.role),
            linked,
            test => Value::Null,
            hardwareKey => false,
            canRequireHardwareKey => writes(&variant.role),
        },
    )
}

/// The real Export en opzeggen, before any end date is set, or with `?state=alleen-lezen` during
/// the read-only days after the vereniging's own notice.
fn export(variant: &Variant) -> Page {
    let bestuur = matches!(variant.role.as_str(), "" | "penningmeester" | "bestuur");
    let read_only = variant.state == "alleen-lezen";
    let leaving = if read_only {
        json!({ "leavesOn": "2026-12-31", "readOnlyUntil": "2027-01-30" })
    } else {
        json!({ "leavesOn": null, "readOnlyUntil": null })
    };
    inertia::render(
        "Settings/Export",
        props! {
            shell => shell(variant),
            canExport => variant.role != "declaratieIndiener",
            leaving => leaving,
            canLeave => bestuur,
            canWithdraw => bestuur && read_only,
        },
    )
}

/// The signed-in person's own settings, one section at a time, on their real pages.
pub async fn account(Params(section): Params<Option<String>>, Query(variant): Query<Variant>) -> laravel::Result<Page> {
    match section.as_deref().unwrap_or("profiel") {
        "profiel" => Ok(profiel(&variant)),
        "passkeys" => Ok(passkeys(&variant)),
        "herstelcodes" => Ok(herstelcodes(&variant)),
        "weergave" => Ok(inertia::render("Account/Weergave", props! { shell => shell(&variant) })),
        "sessies" => Ok(sessies(&variant)),
        "apps" => Ok(apps(&variant)),
        "e-mail" => Ok(email_confirmation(&variant)),
        _ => Err(laravel::abort(404)),
    }
}

/// The real Profiel of a penningmeester with a passkey; `?state=congressus` for a synced member,
/// `?state=wacht` with a new address that waits for its link, `?state=uitgever` for a user who
/// signs in through the vereniging's issuer only.
fn profiel(variant: &Variant) -> Page {
    let synced = variant.state == "congressus";
    let issuer = variant.state == "uitgever";
    inertia::render(
        "Account/Profiel",
        props! {
            shell => shell(variant),
            name => "Sam de Penningmeester",
            email => "penningmeester@example.org",
            pendingEmail => (variant.state == "wacht").then_some("sam@example.org"),
            synced,
            confirm => (!synced && !issuer).then(|| json!({ "publicKey": { "challenge": "c3ludGhldGljLXNpZ24taW4", "rpId": "localhost", "userVerification": "required", "allowCredentials": [] } })),
            issuer,
            reauthenticated => false,
        },
    )
}

/// The real page a confirmation link opens, with its button; `?state=bevestigd` once confirmed.
fn email_confirmation(variant: &Variant) -> Page {
    let waits = variant.state != "bevestigd";
    inertia::render(
        "Auth/EmailConfirmation",
        props! {
            email => waits.then_some("sam@example.org"),
            action => waits.then_some("/_fixtures/account/e-mail"),
        },
    )
}

/// The real Herstelcodes: 8 of 10 codes left, or none for `?state=zonder-passkey`.
fn herstelcodes(variant: &Variant) -> Page {
    let passkey = variant.state != "zonder-passkey";
    inertia::render(
        "Account/Herstelcodes",
        props! {
            shell => shell(variant),
            left => if passkey { 8 } else { 0 },
            total => if passkey { 10 } else { 0 },
            confirm => passkey.then(|| json!({ "publicKey": { "challenge": "c3ludGhldGljLXNpZ24taW4", "rpId": "localhost", "userVerification": "required", "allowCredentials": [] } })),
        },
    )
}

/// The real Sessies: this browser, a phone and a session whose browser named nothing; only this
/// one with `?state=alleen-hier`; `?state=uitgever` for a user who signs in again at the issuer.
fn sessies(variant: &Variant) -> Page {
    let session = |platform: Option<&str>, browser: Option<&str>, last: &str, current: bool| json!({ "platform": platform, "browser": browser, "lastActive": last, "current": current });
    let mut sessions = vec![session(Some("Mac"), Some("Firefox"), "2026-12-20T13:05:00Z", true)];
    let issuer = variant.state == "uitgever";
    if variant.state != "alleen-hier" {
        sessions.push(session(Some("iPhone"), Some("Safari"), "2026-12-20T12:48:00Z", false));
        sessions.push(session(None, None, "2026-12-20T12:40:00Z", false));
    }
    inertia::render(
        "Account/Sessies",
        props! {
            shell => shell(variant),
            sessions,
            confirm => (!issuer).then(|| json!({ "publicKey": { "challenge": "c3ludGhldGljLXNpZ24taW4", "rpId": "localhost", "userVerification": "required", "allowCredentials": [] } })),
            issuer,
            reauthenticated => false,
        },
    )
}

/// The real Passkeys: a synced passkey, an unused one, a security key and one with a long name.
fn passkeys(variant: &Variant) -> Page {
    let passkey = |id: u32, name: &str, created: &str, used: Option<&str>, backed_up: bool, device_bound: bool| json!({ "id": id, "name": name, "created": created, "used": used, "backedUp": backed_up, "deviceBound": device_bound });
    inertia::render(
        "Account/Passkeys",
        props! {
            shell => shell(variant),
            passkeys => [
                passkey(1, "iCloud-sleutelhanger", "2026-09-02", Some("2026-10-03"), true, false),
                passkey(2, "Laptop", "2026-10-01", None, false, false),
                passkey(3, "YubiKey 5C", "2026-09-02", Some("2026-09-15"), false, true),
                passkey(4, "Wachtwoordmanager op de laptop van het bestuur", "2026-11-20", Some("2026-12-01"), false, false),
            ],
            confirm => json!({ "publicKey": { "challenge": "c3ludGhldGljLXNpZ24taW4", "rpId": "localhost", "userVerification": "required", "allowCredentials": [] } }),
            issuer => Value::Null,
            issuerLink => Value::Null,
            openWork => super::open_work(&variant.role, true),
            add => json!({ "publicKey": {
                "rp": { "id": "localhost", "name": "OpenCash" },
                "user": { "id": "c3ludGhldGljLXVzZXI", "name": "penningmeester@example.org", "displayName": "Sam de Penningmeester" },
                "challenge": "c3ludGhldGljLWVucm9s",
                "pubKeyCredParams": [{ "type": "public-key", "alg": -7 }],
                "authenticatorSelection": { "userVerification": "required", "residentKey": "required" },
            } }),
            confirmed => false,
            proposedName => "Mac",
            hardwareKeyDue => false,
            roleNeedsPasskey => false,
            handover => writes(&variant.role) || variant.role == "bestuur",
        },
    )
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

/// The real Bankrekeningen, with Almanakcommissie owning a bank account and one bank account of the
/// ledger not registered yet; `?banner=ponto` with the bank's consent for Ponto ending in 10 days,
/// `?banner=ponto-verlopen` with it ended, `ponto-geblokkeerd` and `ponto-onbereikbaar` with reading
/// stopped, and `ponto-weg` with an account Ponto no longer reads.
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
                { "id": 1, "name": "Bank", "bankCode": "RABO", "iban": "NL05 TEST 0417 1643 00", "ledger": "1100", "kostenplaats": null, "statement": "2026-09-30", "ponto": "linked" },
                { "id": 2, "name": "Bank Almanakcommissie", "bankCode": "TEST", "iban": "NL61 TEST 0001 2345 67", "ledger": "1101", "kostenplaats": almanak, "statement": "2026-09-30",
                  "ponto": (variant.banner == "ponto-weg").then_some("gone") },
            ]),
            ledgerAccounts => json!([{ "value": "4", "number": "1110", "name": "Spaarrekening" }]),
            kostenplaatsen,
            canEdit => writes(&variant.role),
            pontoConsent => match variant.banner.as_str() {
                "ponto" => json!({ "endsAt": "2026-12-29T09:00:00Z", "account": 1, "lapsed": false }),
                "ponto-verlopen" => json!({ "endsAt": "2026-12-18T09:00:00Z", "account": 1, "lapsed": true }),
                "ponto-geblokkeerd" => json!({ "endsAt": null, "account": null, "lapsed": false, "stopped": "blocked", "readAt": "2026-12-18T15:00:00Z" }),
                "ponto-onbereikbaar" => json!({ "endsAt": null, "account": null, "lapsed": false, "stopped": "unreachable", "readAt": "2026-12-18T15:00:00Z" }),
                _ => Value::Null,
            },
        },
    )
}

/// The real Mollie page of Koppelingen: reading from the proposed start, which changes
/// until something is booked, with no single Mollie-saldo account to take (`rekening`), the
/// opening entry it proposes (`beginsaldo`), Mollie unreachable (`onbereikbaar`) and the opening
/// booked with the Congressus profile marked and automatic booking on (`geboekt`), or standing
/// still because who turned it on is no penningmeester any more (`stilgezet`), each with the
/// Mollie balance beside the books; `zonder-webhook` shows a webhook subscription that failed.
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
        "Settings/Koppelingen/Mollie",
        props! {
            shell => shell(variant),
            integration => integration("mollie", "redirect", if account.is_some() { "connected" } else { "attention" }),
            details => json!({
                "organization": "Synthetische Vereniging", "connectedAt": "2026-12-01T10:00:00Z", "start": start,
                "webhook": variant.state != "zonder-webhook",
                "congressusProfile": (variant.state == "geboekt").then_some("pfl_Synthetic01"),
                "balance": balance,
                "automatic": matches!(variant.state.as_str(), "geboekt" | "stilgezet").then(|| json!({
                    "by": "Sam de Penningmeester", "at": "2026-12-02T09:00:00Z", "standsStill": variant.state == "stilgezet",
                })),
                "setup": setup,
            }),
            canEdit => writes(&variant.role),
        },
    )
}

/// The real catalogue of Koppelingen: Mollie connected, the bank consent through Ponto to renew and
/// no Congressus key; with `?state=leeg` nothing is connected and with `?state=gekoppeld`, the site's
/// screenshot, Ponto is connected too.
fn koppelingen(variant: &Variant) -> Page {
    let empty = variant.state == "leeg";
    let ponto = if variant.state == "gekoppeld" {
        "connected"
    } else {
        "attention"
    };
    let card = |slug: &str, kind: &str, connect: &str, status: &str| {
        let mut card = integration(slug, connect, if empty { "notConnected" } else { status });
        card["kind"] = json!(kind);
        card["href"] = json!(format!("/_fixtures/instellingen/{slug}"));
        card
    };

    inertia::render(
        "Settings/Koppelingen",
        props! {
            shell => shell(variant),
            integrations => json!([
                card("mollie", "betalingen", "redirect", "connected"),
                card("ponto", "bank", "redirect", ponto),
                card("congressus", "leden", "apiKey", "notConnected"),
                card("recommand", "facturen", "redirect", "connected"),
                card("mcp", "assistenten", "switch", "connected"),
            ]),

        },
    )
}

/// The real Ponto page with four accounts, one of each status; `?state=bijna` with the bank's
/// consent ending in 10 days, `?state=inlezen` while a read runs, `?state=vernieuwen` after Ponto
/// refused the refresh token, `geblokkeerd` and `onbereikbaar` after a read Ponto blocked or did not
/// answer, and `?state=leeg` shows Ponto not connected.
fn ponto(variant: &Variant) -> Page {
    let renew = variant.state == "vernieuwen";
    let consent = match variant.state.as_str() {
        "bijna" => json!({ "endsAt": "2026-12-29T09:00:00Z", "account": 1, "lapsed": false }),
        "vernieuwen" => json!({ "endsAt": null, "account": null, "lapsed": true }),
        "geblokkeerd" => {
            json!({ "endsAt": null, "account": null, "lapsed": false, "stopped": "blocked", "readAt": "2026-12-02T09:00:00Z" })
        }
        "onbereikbaar" => {
            json!({ "endsAt": null, "account": null, "lapsed": false, "stopped": "unreachable", "readAt": "2026-12-02T09:00:00Z" })
        }
        _ => Value::Null,
    };
    // Koppelingen asks for the penningmeester only where they act: a consent to renew, a blocked organisation.
    let attention = !consent.is_null() && variant.state != "onbereikbaar";
    let details = (variant.state != "leeg").then(|| json!({
        "organization": "Synthetische Vereniging", "connectedAt": "2026-12-01T10:00:00Z",
        "readAt": "2026-12-02T09:00:00Z", "reading": variant.state == "inlezen", "reauthorize": renew,
        "accounts": [
            { "id": 1, "bankCode": "INGB", "label": "…0101", "currency": "EUR", "status": "registered", "consentEndsAt": "2027-03-01T10:00:00Z", "deprecated": false, "startsOn": "2026-09-01" },
            { "id": 2, "bankCode": "BUNQ", "label": "…0202", "currency": "EUR", "status": "unregistered", "consentEndsAt": "2027-03-01T10:00:00Z", "deprecated": false, "startsOn": null },
            { "id": 3, "bankCode": "BUNQ", "label": "…0303", "currency": "GBP", "status": "notEuro", "consentEndsAt": "2027-03-01T10:00:00Z", "deprecated": false, "startsOn": null },
            { "id": 4, "bankCode": null, "label": "MASKEDPAN", "currency": "EUR", "status": "noIban", "consentEndsAt": null, "deprecated": false, "startsOn": null },
        ],
        "consent": consent,
    }));
    let status = match (&details, attention) {
        (None, _) => "notConnected",
        (Some(_), true) => "attention",
        (Some(_), false) => "connected",
    };

    inertia::render(
        "Settings/Koppelingen/Ponto",
        props! {
            shell => shell(variant),
            integration => integration("ponto", "redirect", status),
            details,
            canEdit => writes(&variant.role),
        },
    )
}

/// The real Recommand page with one e-invoice the reader refused; `?state=ophalen` while a fetch
/// runs, `?state=opnieuw` after Recommand refused the grant, `?state=onbereikbaar` after a fetch
/// Recommand did not answer, `?state=geen-kvk` for a vereniging without a KvK number or btw-id and
/// `?state=leeg` shows Recommand not linked.
fn recommand(variant: &Variant) -> Page {
    let state = variant.state.as_str();
    let linked = !matches!(state, "leeg" | "geen-kvk");
    let details = linked.then(|| json!({
        "team": "Synthetische Vereniging", "connectedAt": "2026-12-01T10:00:00Z", "peppolId": "0106:12345678",
        "fetchedAt": "2026-12-02T05:30:00Z",
        "outcome": match state { "opnieuw" => "refused_token", "onbereikbaar" => "unreachable", _ => "fetched" },
        "fetching": state == "ophalen", "relink": state == "opnieuw",
        "refused": [{ "id": 1, "sender": "0106:87654321", "reason": "invoiceUnbalanced|TaxInclusiveAmount (BT-112)", "fetchedAt": "2026-12-02T05:30:00Z" }],
    }));
    let mut integration = integration(
        "recommand",
        "redirect",
        match (linked, state) {
            (false, _) => "notConnected",
            (true, "opnieuw") => "attention",
            (true, _) => "connected",
        },
    );
    integration["eligible"] = json!(state != "geen-kvk");

    inertia::render(
        "Settings/Koppelingen/Recommand",
        props! {
            shell => shell(variant),
            integration,
            details,
            canEdit => writes(&variant.role),
        },
    )
}

/// The real Congressus page with 42 invoices read and one refused; `?state=verlopen` with the key
/// expired, `?state=webhook` with the webhook refused and `?state=leeg` without a key.
fn congressus(variant: &Variant) -> Page {
    let expired = variant.state == "verlopen";
    let details = (variant.state != "leeg").then(|| {
        json!({
            "savedAt": "2026-09-02T10:00:00Z",
            "syncOutcome": if expired { "expired" } else { "synced" },
            "syncedAt": "2026-12-01T04:00:00Z", "syncAttemptedAt": "2026-12-02T04:00:00Z",
            "refused": [{ "id": 1017, "field": "price_incl" }], "invoices": 42,
            "members": {
                "statuses": if expired { Value::Null } else { json!([
                    { "id": 1, "name": "Lid", "archived": false, "deceased": false },
                    { "id": 2, "name": "Erelid", "archived": false, "deceased": false },
                    { "id": 3, "name": "Oud-lid", "archived": true, "deceased": false },
                ]) },
                "chosen": null, "signIn": true, "issuer": true,
                "outcome": if expired { "expired" } else { "synced" },
                "syncedAt": "2026-12-02T04:00:00Z", "relaties": 214, "users": 187,
                "webhookRefused": variant.state == "webhook",
            },
        })
    });
    let status = match (&details, expired) {
        (None, _) => "notConnected",
        (Some(_), true) => "attention",
        (Some(_), false) => "connected",
    };

    inertia::render(
        "Settings/Koppelingen/Congressus",
        props! {
            shell => shell(variant),
            integration => integration("congressus", "apiKey", status),
            details,
            canEdit => writes(&variant.role),
        },
    )
}

/// Synthetic MCP connections as `McpConnection` sends them, with the user's name or without.
fn mcp_connections(named: bool) -> Value {
    let connection = |id: u32, user: &str, client: &str, host: &str, scopes: &[&str], last: &str| {
        json!({
            "id": id, "user": named.then_some(user), "client": client, "host": host, "scopes": scopes,
            "connectedAt": "2026-12-01T10:00:00Z", "lastUsedAt": last,
        })
    };
    json!([
        connection(
            1,
            "Sam de Penningmeester",
            "Claude",
            "claude.ai",
            &["declaraties", "boekhouding:lezen", "boekhouding:schrijven"],
            "2026-12-20T12:58:00Z"
        ),
        connection(
            2,
            "Kim van de Kascommissie",
            "Synthetische Assistent met een lange naam",
            "assistent.example.org",
            &["boekhouding:lezen"],
            "2026-12-18T09:10:00Z"
        ),
    ])
}

/// The real MCP page of Koppelingen: on with two connections; `?state=leeg` off.
fn mcp(variant: &Variant) -> Page {
    let on = variant.state != "leeg";
    let details = (on && matches!(variant.role.as_str(), "" | "penningmeester" | "aspirant"))
        .then(|| json!({ "connections": mcp_connections(true), "canRevoke": writes(&variant.role) }));

    inertia::render(
        "Settings/Koppelingen/Mcp",
        props! {
            shell => shell(variant),
            integration => integration("mcp", "switch", if on { "connected" } else { "notConnected" }),
            details,
            canEdit => writes(&variant.role),
        },
    )
}

/// The real Gekoppelde apps of Mijn account: two connections, none with `?state=leeg`.
fn apps(variant: &Variant) -> Page {
    let connections = if variant.state == "leeg" {
        json!([])
    } else {
        mcp_connections(false)
    };
    inertia::render(
        "Account/Apps",
        props! { shell => shell(variant), connections, endpoint => "https://app.opencash.nl/mcp" },
    )
}

/// An integration as the handler states it, set up on this server.
fn integration(slug: &str, connect: &str, status: &str) -> Value {
    json!({
        "slug": slug, "connect": connect, "action": format!("/integrations/{slug}"), "status": status, "available": true,
        "eligible": true,
    })
}

/// The real Rekeningschema with a move to a later RGS release waiting: a split code and a code
/// without a mapping, both open, or chosen with `?state=bevestigd`.
pub async fn rekeningschema(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    // code, parent, level, D/C, omslagcode, bookable, description (which may hold commas).
    let sheet: Vec<Vec<&str>> = include_str!("../../../../database/rgs/rgs-3.9.csv")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.splitn(7, ',').collect())
        .collect();
    let described: HashMap<&str, (&str, &str)> = sheet.iter().map(|f| (f[0], (f[1], f[6]))).collect();
    let code = |code: &str| json!({ "code": code, "description": described[code].1 });
    let accounts: Vec<Value> = chart()?
        .into_iter()
        .enumerate()
        .map(|(id, row)| {
            // The two reserves the vereniging renamed, as the reports and the beginbalans show them.
            let (name, rgs, enabled) = match row.number.as_str() {
                "0520" => ("Reserve nieuwe tap", "BEivBerBer", true),
                "0530" => ("Reserve jubileumboek", "BEivBerBer", true),
                _ => (row.name.as_str(), row.rgs.as_str(), row.on == "ja"),
            };
            json!({
                "id": id + 1, "number": row.number, "name": name, "nameNl": name, "nameEn": name,
                "rgs": rgs, "rgsDescription": described[rgs].1, "kind": row.kind(), "enabled": enabled,
                "vrijgesteld": false, "fitsSide": true,
            })
        })
        .collect();
    // The bookable codes of rubriek WBed under their parent, as Account::rgs_codes heads them.
    let mut groups: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    for f in sheet.iter().filter(|f| f[0].starts_with("WBed") && f[5] == "t") {
        groups.entry(f[1]).or_default().push(code(f[0]));
    }
    let rubriek: Vec<Value> = groups.values().flatten().cloned().collect();
    let rgs_codes: Vec<Value> = groups
        .into_iter()
        .map(|(parent, codes)| {
            let (above, description) = described[parent];
            let description = if parent.len() > 7 {
                format!("{} · {description}", described[above].1)
            } else {
                description.to_owned()
            };
            json!({ "code": parent, "description": description, "codes": codes })
        })
        .collect();
    let confirmed = variant.state == "bevestigd";
    let rgs_move = json!({
        "version": "3.10",
        "confirmed": confirmed,
        "choices": [
            { "id": 46, "number": "4200", "name": "Huur verenigingsruimte", "rgs": "WBedHuiBeh",
              "options": [code("WBedHuiBeh"), code("WBedHuiLee")], "chosen": confirmed.then_some("WBedHuiBeh") },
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
            rgsCodes => inertia::optional(async move || rgs_codes.clone()),
            rgsMove => rgs_move,
            canEdit => writes(&variant.role),
        },
    ))
}

/// An untested Google issuer after a test sign-in that the issuer refused: the flash the real
/// callback sets, then the page.
pub async fn inloggen_mislukt(inertia: Inertia) -> laravel::Result<Redirect> {
    inertia.flash("issuer", "refused");
    Ok(Redirect::to("/_fixtures/instellingen/inloggen?state=ongetest"))
}

/// The sign-in pages a member sees (`e-mail` first, `methoden` with the vereniging picker), with
/// the vereniging this browser signed in to last. The passkey challenge is synthetic.
pub async fn aanmelden_als_lid(Params(page): Params<String>) -> laravel::Result<Page> {
    let options = json!({ "publicKey": { "challenge": "c3ludGhldGlj", "rpId": "localhost", "allowCredentials": [], "userVerification": "required", "timeout": 60000 } });
    let last = json!({ "id": 1, "name": "Studievereniging Voorbeeld", "city": "Utrecht", "logo": null });
    let component = match page.as_str() {
        "e-mail" => "Auth/SignIn",
        "methoden" => "Auth/SignInMethods",
        _ => return Err(laravel::abort(404)),
    };
    Ok(inertia::render(component, props! { options => options, last => last }))
}
