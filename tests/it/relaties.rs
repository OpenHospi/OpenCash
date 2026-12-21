// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Relaties and their open items (#973), and the Openstaande posten report of them (#963).

use app::congressus::members::Member;
use app::models::relatie::{holds_open_items, open_items};
use app::models::report;
use app::models::{
    AuditAction, AuditRecord, Boekjaar, Boekjaren, Document, Grant, JournalEntry, JournalLine, Leaving, Length,
    NewEntry, NewLine, Open, PostingError, REDACTED, Relatie, RelatieForm, RelatieId, RelatieKind, Role, User,
    VerenigingId, typed_iban,
};
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use opencash_money::{Cents, Side};
use serde_json::{Value, json};

use super::bank_import::{iban, number};
use super::database::check_now;
use super::documents::{photo, session};
use super::verenigingen::{give_role, member, vereniging};

/// A memoriaal of 2026-10-05 with `lines`.
fn memoriaal(description: &str, lines: Value) -> Value {
    json!({ "kind": "memoriaal", "date": "2026-10-05", "description": description, "lines": lines })
}

/// Adds a relatie as `pen` and returns its id.
pub(crate) async fn add(
    app: &Application,
    pen: &User,
    vereniging: VerenigingId,
    name: &str,
) -> laravel::Result<RelatieId> {
    app.post("/relaties")
        .acting_as(pen)
        .with_session(session(vereniging))
        .json(json!({ "name": name, "kind": "sponsor", "iban": null }))
        .await
        .assert_redirect();
    vereniging
        .scope(async || {
            for relatie in Relatie::query().get().await? {
                if relatie.decrypt_name().await? == name {
                    return Ok(relatie.id);
                }
            }
            Err(laravel::Error::msg("no such relatie"))
        })
        .await
}

async fn audited(vereniging: VerenigingId, action: AuditAction) -> laravel::Result<u64> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(action))
                .count()
                .await
        })
        .await
}

// NOTE: #973 (owner, 2026-12-19): the debiteuren, the receivables from leden, the crediteuren and
// the declaraties still to pay hold open items per relatie; RGS 3.9 names them.
#[test]
fn only_the_open_item_accounts_name_a_relatie() {
    for code in ["BVorDebHad", "BVorOvrLek", "BSchCreHac", "BSchOvsLed"] {
        assert!(holds_open_items(code), "{code}");
    }
    for code in ["BLimBan", "BSchBepBtw", "BVorOvr", "BVorTusTovTvp", "WOvbSgbBvlBvl"] {
        assert!(!holds_open_items(code), "{code}");
    }
}

#[laravel::test]
async fn the_penningmeester_adds_renames_and_forgets_a_relatie(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let id = add(&app, &pen, a, "Sponsor Fietsenmaker").await?;

    app.put(format!("/relaties/{id}"))
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "name": "Fietsenmaker Zuid", "kind": "leverancier", "iban": iban(7).to_lowercase() }))
        .await
        .assert_redirect();
    app.put(format!("/relaties/{id}"))
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "name": "Fietsenmaker Zuid", "kind": "leverancier", "iban": "NL00 TEST 0000 0000 07" }))
        .await
        .assert_invalid(&["iban"]);
    app.post("/relaties")
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "name": "   ", "kind": "overig" }))
        .await
        .assert_invalid(&["name"]);
    let relatie = a.scope(async || Relatie::of(&pen, id).await).await?;
    assert_eq!(
        a.scope(async || relatie.decrypt_name().await).await?,
        "Fietsenmaker Zuid"
    );
    assert_eq!(relatie.kind, RelatieKind::Leverancier);
    assert_eq!(a.scope(async || relatie.decrypt_iban().await).await?, Some(iban(7)));
    assert!(
        !relatie.name.windows(10).any(|part| part == b"Fietsenmak"),
        "the name is encrypted"
    );

    app.delete(format!("/relaties/{id}"))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_redirect();
    let relatie = a.scope(async || Relatie::of(&pen, id).await).await?;
    assert_eq!(a.scope(async || relatie.decrypt_name().await).await?, REDACTED);
    assert_eq!((relatie.iban, relatie.iban_index), (None, None));
    assert_eq!(audited(a, AuditAction::RelatieAdded).await?, 1);
    assert_eq!(audited(a, AuditAction::RelatieChanged).await?, 1);
    assert_eq!(audited(a, AuditAction::RelatieForgotten).await?, 1);

    Ok(())
}

// NOTE: #973 (owner, 2026-12-19): the open items of a relatie are the saldo of its lines, so the
// settlement with the same relatie nets them out; lines without one count as Overig.
#[laravel::test]
async fn open_items_add_up_per_relatie_and_a_settlement_nets_them_out(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (debiteuren, crediteuren, bank, sponsoring, drukwerk) = (
        number(a, "1200").await?,
        number(a, "1400").await?,
        number(a, "1100").await?,
        number(a, "8200").await?,
        number(a, "4300").await?,
    );
    let sponsor = add(&app, &pen, a, "Sponsor Fietsenmaker").await?;
    let drukker = add(&app, &pen, a, "Drukkerij De Letter").await?;
    let post = async |description: &str, lines: Value| {
        app.post("/boekingen")
            .acting_as(&pen)
            .with_session(session(a))
            .json(memoriaal(description, lines))
            .await
            .assert_redirect_to("/boekingen");
    };
    post(
        "Sponsorcontract",
        json!([
            { "account": debiteuren, "debit": "50000", "relatie": sponsor.to_string() },
            { "account": sponsoring, "credit": "50000" },
        ]),
    )
    .await;
    post(
        "Eerste termijn",
        json!([
            { "account": bank, "debit": "20000" },
            { "account": debiteuren, "credit": "20000", "relatie": sponsor.to_string() },
        ]),
    )
    .await;
    post(
        "Drukwerk almanak",
        json!([
            { "account": drukwerk, "debit": "30000" },
            { "account": crediteuren, "credit": "30000", "relatie": drukker.to_string() },
        ]),
    )
    .await;
    post(
        "Oude vordering",
        json!([
            { "account": debiteuren, "debit": "1500" },
            { "account": sponsoring, "credit": "1500" },
        ]),
    )
    .await;
    a.scope(check_now).await?;

    let open = a.scope(async || open_items(a, date(2026, 10, 31)).await).await?;
    assert_eq!(
        open.get(&Some(sponsor)),
        Some(&Open {
            receivable: 30_000,
            payable: 0
        })
    );
    assert_eq!(
        open.get(&Some(drukker)),
        Some(&Open {
            receivable: 0,
            payable: 30_000
        })
    );
    assert_eq!(
        open.get(&None),
        Some(&Open {
            receivable: 1_500,
            payable: 0
        })
    );
    let before = a.scope(async || open_items(a, date(2026, 10, 4)).await).await?;
    assert!(before.values().all(|open| open.settled()), "{before:?}");

    // A reversal names the relatie of each line it reverses.
    let contract = a
        .scope(async || {
            JournalEntry::query()
                .filter(JournalEntry::number.eq(1))
                .first_or_fail()
                .await
        })
        .await?;
    a.scope(async || JournalEntry::reverse(&pen, "test", contract.id, date(2026, 10, 6), "Storno".into()).await)
        .await?;
    let reversed = a
        .scope(async || {
            JournalLine::query()
                .filter(JournalLine::account_id.eq(debiteuren) & JournalLine::amount.eq(Cents::new(-50_000)?))
                .first_or_fail()
                .await
        })
        .await?;
    assert_eq!(reversed.relatie_id, Some(sponsor));
    let open = a.scope(async || open_items(a, date(2026, 10, 31)).await).await?;
    assert_eq!(
        open.get(&Some(sponsor)),
        Some(&Open {
            receivable: -20_000,
            payable: 0
        })
    );

    app.get("/relaties")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Relaties/Index")
        .equals("rows.0.name", "Drukkerij De Letter")
        .equals("rows.0.payable", 30_000)
        .equals("overig.receivable", 1_500);
    app.get(format!("/relaties/{sponsor}"))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Relaties/Show")
        .equals("relatie.name", "Sponsor Fietsenmaker")
        .equals("rows.0.description", "Sponsorcontract")
        .equals("rows.0.cents", 50_000);
    app.get("/boekingen/nieuw")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals(&format!("lastRelaties.{debiteuren}"), json!(sponsor))
        .equals(&format!("lastRelaties.{crediteuren}"), json!(drukker));

    Ok(())
}

#[laravel::test]
async fn only_an_open_item_line_of_the_own_vereniging_names_a_relatie(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let (bank, sponsoring) = (number(a, "1100").await?, number(a, "8200").await?);
    let sponsor = add(&app, &pen, a, "Sponsor Fietsenmaker").await?;
    let debiteuren_b = number(b, "1200").await?;
    let sponsoring_b = number(b, "8200").await?;

    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(memoriaal(
            "Sponsoring",
            json!([
                { "account": bank, "debit": "1000", "relatie": sponsor.to_string() },
                { "account": sponsoring, "credit": "1000" },
            ]),
        ))
        .await
        .assert_invalid(&["lines.0.relatie"]);
    app.post("/boekingen")
        .acting_as(&pen_b)
        .with_session(session(b))
        .json(memoriaal(
            "Sponsoring",
            json!([
                { "account": debiteuren_b, "debit": "1000", "relatie": sponsor.to_string() },
                { "account": sponsoring_b, "credit": "1000" },
            ]),
        ))
        .await
        .assert_invalid(&["lines.0.relatie"]);
    let lines = a.scope(async || JournalLine::query().count().await).await?
        + b.scope(async || JournalLine::query().count().await).await?;
    assert_eq!(lines, 0);

    Ok(())
}

async fn holder(pen: &User, name: &str, grant: Grant, books: bool) -> laravel::Result<User> {
    let holder = member(name).await?;
    give_role(pen, holder.id, grant).await?;
    if books {
        Role::set_may_book(pen, holder.id, true).await?;
    }

    Ok(holder)
}

// NOTE: #973 decision 1 (2026-12-19): every ledger role reads the relaties, only the penningmeester
// adds, changes or forgets one; a member and another vereniging reach none.
#[laravel::test]
async fn every_ledger_role_reads_the_relaties_and_only_the_penningmeester_changes_them(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let id = add(&app, &pen, a, "Sponsor Fietsenmaker").await?;
    let (readers, lid) = a
        .scope(async || {
            Ok((
                vec![
                    holder(&pen, "boeker", Grant::Bestuur, true).await?,
                    holder(&pen, "aspirant", Grant::AspirantPenningmeester, false).await?,
                    holder(
                        &pen,
                        "kas",
                        Grant::Kascommissie {
                            appointed_on: date(2026, 10, 1),
                        },
                        false,
                    )
                    .await?,
                ],
                member("lid").await?,
            ))
        })
        .await?;
    let change = json!({ "name": "Overgenomen", "kind": "overig" });

    for user in &readers {
        app.get("/relaties")
            .acting_as(user)
            .with_session(session(a))
            .await
            .assert_ok();
        app.get(format!("/relaties/{id}"))
            .acting_as(user)
            .with_session(session(a))
            .await
            .assert_ok()
            .assert_inertia()
            .equals("canConfigure", false);
        app.post("/relaties")
            .acting_as(user)
            .with_session(session(a))
            .json(change.clone())
            .await
            .assert_forbidden();
        app.put(format!("/relaties/{id}"))
            .acting_as(user)
            .with_session(session(a))
            .json(change.clone())
            .await
            .assert_forbidden();
        app.delete(format!("/relaties/{id}"))
            .acting_as(user)
            .with_session(session(a))
            .await
            .assert_forbidden();
    }
    app.get("/relaties")
        .acting_as(&lid)
        .with_session(session(a))
        .await
        .assert_forbidden();
    app.get(format!("/relaties/{id}"))
        .acting_as(&lid)
        .with_session(session(a))
        .await
        .assert_forbidden();
    app.put(format!("/relaties/{id}"))
        .acting_as(&lid)
        .with_session(session(a))
        .json(change.clone())
        .await
        .assert_forbidden();

    app.get(format!("/relaties/{id}"))
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_not_found();
    app.put(format!("/relaties/{id}"))
        .acting_as(&pen_b)
        .with_session(session(b))
        .json(change)
        .await
        .assert_not_found();
    app.delete(format!("/relaties/{id}"))
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_not_found();
    app.get("/relaties")
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_inertia()
        .equals("rows", json!([]));
    let relatie = a.scope(async || Relatie::of(&pen, id).await).await?;
    assert_eq!(
        a.scope(async || relatie.decrypt_name().await).await?,
        "Sponsor Fietsenmaker"
    );

    Ok(())
}

// NOTE: #973: posting refuses a relatie on any other account, whichever source posts the entry.
#[laravel::test]
async fn posting_refuses_a_relatie_on_an_account_without_open_items(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (bank, sponsoring) = (number(a, "1100").await?, number(a, "8200").await?);
    let sponsor = add(&app, &pen, a, "Sponsor Fietsenmaker").await?;
    let line = |account, side, relatie| NewLine {
        relatie,
        ..super::journal::line(account, side, 1_000)
    };
    let entry = NewEntry::new(
        date(2026, 10, 5),
        "Sponsoring".into(),
        vec![
            line(bank, Side::Debit, Some(sponsor)),
            line(sponsoring, Side::Credit, None),
        ],
    )?;

    let refused = a
        .scope(async || JournalEntry::post(&pen, "test", entry).await)
        .await
        .unwrap_err();
    assert!(
        matches!(
            refused.downcast_ref::<PostingError>(),
            Some(PostingError::RelatieElsewhere)
        ),
        "{refused}"
    );

    Ok(())
}

/// Books a sponsor contract of 500,00 with 200,00 paid, 300,00 of drukwerk on credit, 15,00 open
/// without a relatie and a relatie whose 40,00 is settled; returns the sponsor and the drukker.
async fn open_book(app: &Application, pen: &User, a: VerenigingId) -> laravel::Result<(RelatieId, RelatieId)> {
    let (debiteuren, crediteuren, bank, sponsoring, drukwerk) = (
        number(a, "1200").await?,
        number(a, "1400").await?,
        number(a, "1100").await?,
        number(a, "8200").await?,
        number(a, "4300").await?,
    );
    let sponsor = add(app, pen, a, "Sponsor Fietsenmaker").await?;
    let drukker = add(app, pen, a, "Drukkerij De Letter").await?;
    let betaald = add(app, pen, a, "Afgerekend").await?;
    for (description, lines) in [
        (
            "Sponsorcontract",
            json!([
                { "account": debiteuren, "debit": "50000", "relatie": sponsor.to_string() },
                { "account": sponsoring, "credit": "50000" },
            ]),
        ),
        (
            "Eerste termijn",
            json!([
                { "account": bank, "debit": "20000" },
                { "account": debiteuren, "credit": "20000", "relatie": sponsor.to_string() },
            ]),
        ),
        (
            "Drukwerk almanak",
            json!([
                { "account": drukwerk, "debit": "30000" },
                { "account": crediteuren, "credit": "30000", "relatie": drukker.to_string() },
            ]),
        ),
        (
            "Oude vordering",
            json!([
                { "account": debiteuren, "debit": "1500" },
                { "account": sponsoring, "credit": "1500" },
            ]),
        ),
        (
            "Gefactureerd en betaald",
            json!([
                { "account": debiteuren, "debit": "4000", "relatie": betaald.to_string() },
                { "account": bank, "debit": "4000" },
                { "account": debiteuren, "credit": "4000", "relatie": betaald.to_string() },
                { "account": sponsoring, "credit": "4000" },
            ]),
        ),
    ] {
        app.post("/boekingen")
            .acting_as(pen)
            .with_session(session(a))
            .json(memoriaal(description, lines))
            .await
            .assert_redirect_to("/boekingen");
    }
    a.scope(check_now).await?;

    Ok((sponsor, drukker))
}

// NOTE: #963 (owner, 2026-12-19): the open items per relatie by name, a settled relatie left out
// and Overig last, add up to the debiteuren and crediteuren of the balans.
#[laravel::test]
async fn openstaande_posten_list_each_relatie_with_overig_last_and_add_up_to_the_balans(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (sponsor, drukker) = open_book(&app, &pen, a).await?;
    let saldi = a
        .scope(async || {
            let boekjaren = Boekjaren::of(a, None).await?;
            report::saldi(boekjaren.shown(), boekjaren.shown()).await
        })
        .await?;
    let saldo = |number: &str| {
        saldi
            .iter()
            .find(|saldo| saldo.number == number)
            .map_or(0, |saldo| saldo.cents.get())
    };
    // 500,00 - 200,00 + 15,00 + 40,00 - 40,00 receivable, 300,00 payable.
    assert_eq!(saldo("1200"), 31_500);
    assert_eq!(-saldo("1400"), 30_000);

    app.get("/rapporten/openstaande-posten?datum=2026-10-31")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Rapporten/OpenstaandePosten")
        .equals("datum", "2026-10-31")
        .equals(
            "lines",
            json!([
                { "relatie": drukker, "name": "Drukkerij De Letter", "receivable": 0, "payable": 30_000 },
                { "relatie": sponsor, "name": "Sponsor Fietsenmaker", "receivable": 30_000, "payable": 0 },
                { "relatie": null, "name": null, "receivable": 1_500, "payable": 0 },
            ]),
        )
        .equals("total", json!({ "receivable": 31_500, "payable": 30_000 }));
    app.get("/rapporten/openstaande-posten?datum=2026-10-04")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("lines", json!([]))
        .equals("total", json!({ "receivable": 0, "payable": 0 }));

    let csv = app
        .get("/rapporten/openstaande-posten?datum=2026-10-31&formaat=csv")
        .acting_as(&pen)
        .with_session(session(a))
        .await;
    // NOTE: #1445: the heading and the file name write the date in full, as the ALV-overzicht does.
    csv.assert_ok()
        .assert_download("Openstaande posten per 31 oktober 2026.csv");
    assert_eq!(
        String::from_utf8_lossy(csv.bytes()),
        "Relatie,Te ontvangen,Te betalen\n\
         Drukkerij De Letter,0.00,300.00\n\
         Sponsor Fietsenmaker,300.00,0.00\n\
         Overig,15.00,0.00\n\
         Totaal,315.00,300.00\n"
    );
    for (format, magic) in [("xlsx", &b"PK"[..]), ("pdf", &b"%PDF"[..])] {
        let file = app
            .get(format!(
                "/rapporten/openstaande-posten?datum=2026-10-31&formaat={format}"
            ))
            .acting_as(&pen)
            .with_session(session(a))
            .await;
        file.assert_ok();
        assert!(file.bytes().starts_with(magic), "{format}");
        if format == "pdf" {
            let document = lopdf::Document::load_mem(file.bytes()).expect("a PDF");
            let text = document.extract_text(&[1]).expect("the text extracts");
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(text.contains("Openstaande posten per 31 oktober 2026"), "{text}");
            assert!(!text.contains("2026-10-31"), "{text}");
        }
    }
    let mut english = session(a);
    english["locale"] = json!("en");
    app.get("/rapporten/openstaande-posten?datum=2026-10-31&formaat=csv")
        .acting_as(&pen)
        .with_session(english)
        .await
        .assert_ok()
        .assert_download("Open items as at 31 October 2026.csv");

    Ok(())
}

/// The Dutch month names, as the ALV-overzicht writes a date.
const MONTHS: [&str; 12] = [
    "januari",
    "februari",
    "maart",
    "april",
    "mei",
    "juni",
    "juli",
    "augustus",
    "september",
    "oktober",
    "november",
    "december",
];

// NOTE: #963: the toelichting of the ALV-overzicht lists the open items at the balansdatum.
#[laravel::test]
async fn the_toelichting_lists_the_open_items_at_the_balansdatum(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    open_book(&app, &pen, a).await?;
    let ends_on = a
        .scope(async || Ok(Boekjaren::of(a, None).await?.shown().ends_on))
        .await?;

    let response = app
        .get("/rapporten/alv-overzicht?formaat=csv")
        .acting_as(&pen)
        .with_session(session(a))
        .await;
    response.assert_ok();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(response.bytes().to_vec())).expect("a ZIP");
    let mut file = zip
        .by_name(&format!(
            "Openstaande posten per {} {} {}.csv",
            ends_on.day(),
            MONTHS[usize::try_from(ends_on.month()).expect("a month") - 1],
            ends_on.year()
        ))
        .expect("the open items are part of the toelichting");
    let mut text = String::new();
    std::io::Read::read_to_string(&mut file, &mut text).expect("a CSV is text");
    assert!(text.ends_with("Overig,15.00,0.00\nTotaal,315.00,300.00\n"), "{text}");

    Ok(())
}

// NOTE: decision on #108 (2026-12-19): every role that reads the books reads the open items; a
// member reads none, and another vereniging sees only its own.
#[laravel::test]
async fn every_ledger_role_reads_the_openstaande_posten_and_a_member_none(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    open_book(&app, &pen, a).await?;
    let (readers, lid) = a
        .scope(async || {
            Ok((
                vec![
                    holder(&pen, "bestuur", Grant::Bestuur, false).await?,
                    holder(&pen, "aspirant", Grant::AspirantPenningmeester, false).await?,
                    holder(
                        &pen,
                        "kas",
                        Grant::Kascommissie {
                            appointed_on: date(2026, 10, 1),
                        },
                        false,
                    )
                    .await?,
                ],
                member("lid").await?,
            ))
        })
        .await?;
    let url = "/rapporten/openstaande-posten?datum=2026-10-31";

    for user in &readers {
        app.get(url)
            .acting_as(user)
            .with_session(session(a))
            .await
            .assert_ok()
            .assert_inertia()
            .equals("total", json!({ "receivable": 31_500, "payable": 30_000 }));
    }
    app.get(url)
        .acting_as(&lid)
        .with_session(session(a))
        .await
        .assert_forbidden();
    app.get(format!("{url}&formaat=csv"))
        .acting_as(&lid)
        .with_session(session(a))
        .await
        .assert_forbidden();
    app.get(url)
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("lines", json!([]))
        .equals("total", json!({ "receivable": 0, "payable": 0 }));

    Ok(())
}

/// The names of the relaties `/relaties<query>` lists for `user` of `vereniging`.
async fn listed(app: &Application, user: &User, vereniging: VerenigingId, query: &str) -> Vec<String> {
    let response = app
        .get(format!("/relaties{query}"))
        .acting_as(user)
        .with_session(session(vereniging))
        .await;
    response.assert_ok();
    let page = response.assert_inertia();
    page.component("Relaties/Index");
    page.prop("rows")
        .and_then(Value::as_array)
        .expect("the page lists relaties")
        .iter()
        .map(|relatie| relatie["name"].as_str().expect("a name").to_owned())
        .collect()
}

/// Keeps Congressus member `id` with `number` as the member sync does.
async fn synced(vereniging: VerenigingId, id: i64, name: &str, number: &str) -> laravel::Result<Relatie> {
    let member = Member {
        id,
        name: name.to_owned(),
        username: Some(number.to_owned()),
        email: None,
        iban: None,
        status: None,
        deleted: false,
    };
    vereniging
        .scope(async || Relatie::keep_member(vereniging, &member, None).await)
        .await
}

/// A vereniging with a sponsor that owes 500 euros and has an IBAN, a supplier, a member with a
/// member number, a former member, and a member with an account in OpenCash.
async fn many(app: &Application) -> laravel::Result<(VerenigingId, User, RelatieId)> {
    let (a, pen) = vereniging(app, "A").await?;
    let sponsor = a
        .scope(async || {
            let iban = typed_iban(&iban(7)).expect("a synthetic IBAN");
            let form = |name, kind, iban| RelatieForm { name, kind, iban };
            Relatie::add(&pen, form("Drukkerij De Letter", RelatieKind::Leverancier, None)).await?;
            Ok(
                Relatie::add(&pen, form("Sponsor Fietsenmaker", RelatieKind::Sponsor, Some(&iban)))
                    .await?
                    .id,
            )
        })
        .await?;
    synced(a, 41, "Anna de Vries", "L-1042").await?;
    let former = synced(a, 42, "Bram Oud", "L-1043").await?;
    a.scope(async || {
        let index = former.congressus_member_index.clone().expect("a synced member");
        Relatie::leave_members(a, Leaving::Only(&index)).await?;
        let eva = member("eva").await?;
        Relatie::for_user(&pen, &eva).await?;
        Ok(())
    })
    .await?;
    let (debiteuren, sponsoring) = (number(a, "1200").await?, number(a, "8200").await?);
    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(memoriaal(
            "Sponsorcontract",
            json!([
                { "account": debiteuren, "debit": "50000", "relatie": sponsor.to_string() },
                { "account": sponsoring, "credit": "50000" },
            ]),
        ))
        .await
        .assert_redirect_to("/boekingen");

    Ok((a, pen, sponsor))
}

// NOTE: #1285 (owner, 2026-12-20): the names and member numbers are encrypted, so the search
// decrypts them; an exact IBAN or e-mail address matches its blind index.
#[laravel::test]
async fn the_relaties_are_found_by_name_member_number_iban_and_e_mail(app: Application) -> laravel::Result<()> {
    let (a, pen, _) = many(&app).await?;

    assert_eq!(listed(&app, &pen, a, "?zoek=FIETS").await, ["Sponsor Fietsenmaker"]);
    assert_eq!(listed(&app, &pen, a, "?zoek=l-1042").await, ["Anna de Vries"]);
    let typed = iban(7).to_lowercase();
    let spaced: String = typed
        .chars()
        .enumerate()
        .flat_map(|(place, c)| (place > 0 && place % 4 == 0).then_some(' ').into_iter().chain([c]))
        .collect();
    assert_eq!(
        listed(&app, &pen, a, &format!("?zoek={}", spaced.replace(' ', "+"))).await,
        ["Sponsor Fietsenmaker"]
    );
    assert_eq!(listed(&app, &pen, a, "?zoek=EVA%40example.test").await, ["eva"]);
    assert_eq!(listed(&app, &pen, a, "?zoek=example.test").await, Vec::<String>::new());
    assert!(listed(&app, &pen, a, "?zoek=Niemand").await.is_empty());

    Ok(())
}

// NOTE: #1285 (owner, 2026-12-20): the facets Soort, Openstaand and Status, the active relaties by
// default, each counted over the rows the search and the other facets keep.
#[laravel::test]
async fn the_relaties_filter_on_kind_open_and_status_and_count_each_facet(app: Application) -> laravel::Result<()> {
    let (a, pen, _) = many(&app).await?;

    assert_eq!(
        listed(&app, &pen, a, "").await,
        ["Anna de Vries", "Drukkerij De Letter", "eva", "Sponsor Fietsenmaker"]
    );
    assert_eq!(
        listed(&app, &pen, a, "?status[]=actief&status[]=inactief").await,
        [
            "Anna de Vries",
            "Bram Oud",
            "Drukkerij De Letter",
            "eva",
            "Sponsor Fietsenmaker"
        ]
    );
    assert_eq!(listed(&app, &pen, a, "?status[]=inactief").await, ["Bram Oud"]);
    assert_eq!(
        listed(&app, &pen, a, "?openstaand[]=te-ontvangen").await,
        ["Sponsor Fietsenmaker"]
    );
    assert!(listed(&app, &pen, a, "?openstaand[]=te-betalen").await.is_empty());
    assert_eq!(listed(&app, &pen, a, "?soort[]=lid").await, ["Anna de Vries", "eva"]);
    assert_eq!(
        listed(&app, &pen, a, "?soort[]=lid&status[]=actief&status[]=inactief").await,
        ["Anna de Vries", "Bram Oud", "eva"]
    );
    assert_eq!(
        listed(&app, &pen, a, "?soort[]=leverancier&soort[]=sponsor").await,
        ["Drukkerij De Letter", "Sponsor Fietsenmaker"]
    );
    app.get("/relaties?soort[]=lid")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("table.facets.soort.picked", json!(["lid"]))
        .equals(
            "table.facets.soort.counts",
            json!({ "lid": 2, "leverancier": 1, "sponsor": 1, "overig": 0 }),
        )
        .equals(
            "table.facets.openstaand.counts",
            json!({ "te-ontvangen": 0, "te-betalen": 0 }),
        )
        .equals("table.facets.status.picked", json!(["actief"]))
        .equals("table.facets.status.counts", json!({ "actief": 2, "inactief": 1 }));
    app.get("/relaties?openstaand[]=te-ontvangen&zoek=Fiets")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("table.query.zoek", "Fiets")
        .equals("table.facets.openstaand.picked", json!(["te-ontvangen"]))
        .equals("table.facets.soort.counts.sponsor", 1)
        .equals("table.facets.soort.counts.lid", 0)
        .equals("rows.0.receivable", 50_000);

    Ok(())
}

// NOTE: #1285 (owner, 2026-12-20): a click on a column header sorts on it, up or down; rows with the
// same amount keep the order of their names.
#[laravel::test]
async fn the_relaties_sort_on_each_column_both_ways(app: Application) -> laravel::Result<()> {
    let (a, pen, _) = many(&app).await?;

    assert_eq!(
        listed(&app, &pen, a, "?dir=desc").await,
        ["Sponsor Fietsenmaker", "eva", "Drukkerij De Letter", "Anna de Vries"]
    );
    assert_eq!(
        listed(&app, &pen, a, "?sort=te-ontvangen&dir=desc").await,
        ["Sponsor Fietsenmaker", "Anna de Vries", "Drukkerij De Letter", "eva"]
    );
    assert_eq!(
        listed(&app, &pen, a, "?sort=te-ontvangen").await[3],
        "Sponsor Fietsenmaker"
    );
    assert_eq!(
        listed(&app, &pen, a, "?sort=soort").await,
        ["Anna de Vries", "eva", "Drukkerij De Letter", "Sponsor Fietsenmaker"]
    );
    app.get("/relaties?sort=te-betalen&dir=desc")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals(
            "table.query",
            json!({ "zoek": null, "sort": "te-betalen", "dir": "desc" }),
        );

    Ok(())
}

// NOTE: laravel-rust 0.4 requests.md, "Query string input": a bad parameter of a bookmark falls back
// to its default instead of failing the page.
#[laravel::test]
async fn a_bad_query_shows_the_whole_list(app: Application) -> laravel::Result<()> {
    let (a, pen, _) = many(&app).await?;
    let all = listed(&app, &pen, a, "").await;

    let long = "x".repeat(201);
    for query in [
        "?soort[]=klant&openstaand[]=alles&status[]=misschien&sort=bedrag&dir=omhoog&page=abc".to_owned(),
        "?page=0&per_page=5000".to_owned(),
        format!("?zoek={long}"),
    ] {
        assert_eq!(listed(&app, &pen, a, &query).await, all, "{query}");
    }
    app.get("/relaties?sort=bedrag&per_page=1")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("table.query.sort", "naam")
        .equals("table.query.dir", "asc")
        .equals("table.page.perPage", 50)
        .equals("table.facets.soort.picked", json!([]));

    Ok(())
}

#[laravel::test]
async fn the_relaties_are_listed_fifty_a_page(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || {
        for number in 1..=55 {
            let name = format!("Leverancier {number:02}");
            let form = RelatieForm {
                name: &name,
                kind: RelatieKind::Leverancier,
                iban: None,
            };
            Relatie::add(&pen, form).await?;
        }
        Ok(())
    })
    .await?;

    let first = listed(&app, &pen, a, "").await;
    assert_eq!((first.len(), first[0].as_str()), (50, "Leverancier 01"));
    assert_eq!(
        listed(&app, &pen, a, "?page=2").await,
        (51..=55).map(|n| format!("Leverancier {n}")).collect::<Vec<_>>()
    );
    app.get("/relaties?page=2&zoek=leverancier")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals(
            "table.page",
            json!({ "current": 2, "last": 2, "total": 55, "perPage": 50 }),
        );
    assert!(listed(&app, &pen, a, "?page=3").await.is_empty());
    assert_eq!(listed(&app, &pen, a, "?per_page=25&page=3").await.len(), 5);

    Ok(())
}

#[laravel::test]
async fn another_vereniging_never_finds_a_relatie(app: Application) -> laravel::Result<()> {
    let (_, _, sponsor) = many(&app).await?;
    let (b, pen_b) = vereniging(&app, "B").await?;

    for (place, query) in [
        "",
        "?zoek=Fiets",
        &format!("?zoek={}", iban(7)),
        "?zoek=l-1042",
        "?status[]=inactief",
    ]
    .iter()
    .enumerate()
    {
        assert!(listed(&app, &pen_b, b, query).await.is_empty(), "query {place}");
    }
    app.get(format!("/relaties/{sponsor}"))
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_not_found();

    Ok(())
}

// NOTE: #1285 (owner, 2026-12-20): the relatie page shows everything booked on the relatie, per
// boekjaar or all, with the saldo after each line and the documents of its entry.
#[laravel::test]
async fn the_relatie_shows_its_lines_per_boekjaar_with_saldo_documents_and_totals(
    app: Application,
) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen, sponsor) = many(&app).await?;
    let (b, _) = vereniging(&app, "B").await?;
    let next = a
        .scope(async || Boekjaar::open_next(&pen, Length::TwelveMonths).await)
        .await?;
    let first = a
        .scope(async || Ok(Boekjaren::all(a).await?.into_iter().last().expect("a boekjaar").id))
        .await?;
    let other = b
        .scope(async || Ok(Boekjaren::all(b).await?.into_iter().last().expect("a boekjaar").id))
        .await?;
    let (debiteuren, bank) = (number(a, "1200").await?, number(a, "1100").await?);
    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(
            json!({ "kind": "memoriaal", "date": "2027-10-05", "description": "Tweede termijn", "lines": [
            { "account": bank, "debit": "20000" },
            { "account": debiteuren, "credit": "20000", "relatie": sponsor.to_string() },
        ] }),
        )
        .await
        .assert_redirect_to("/boekingen");
    let contract = a
        .scope(async || {
            // Both boekjaren number their first entry 1.
            JournalEntry::query()
                .filter(JournalEntry::boekjaar_id.eq(first) & JournalEntry::number.eq(1))
                .first_or_fail()
                .await
        })
        .await?;
    app.post(format!("/boekingen/{}/documenten", contract.id))
        .acting_as(&pen)
        .with_session(session(a))
        .attach("files", Attachment::from_data(photo(), "contract.png"))
        .await
        .assert_redirect();
    let document = a.scope(async || Document::query().first_or_fail().await).await?;
    a.scope(check_now).await?;

    let show = |query: String| {
        app.get(format!("/relaties/{sponsor}{query}"))
            .acting_as(&pen)
            .with_session(session(a))
    };
    show(String::new())
        .await
        .assert_ok()
        .assert_inertia()
        .component("Relaties/Show")
        .equals("open.receivable", 50_000)
        .has_count("rows", 2)
        .equals("rows.0.description", "Sponsorcontract")
        .equals("rows.0.number", "2026-0001")
        .equals("rows.0.saldo", 50_000)
        .equals(
            "rows.0.documents",
            json!([{ "id": document.id, "name": "contract.png" }]),
        )
        .equals("rows.1.saldo", 30_000)
        .equals("rows.1.documents", json!([]))
        .equals("totals", json!({ "debit": 50_000, "credit": 20_000, "net": 30_000 }))
        .equals(
            "years",
            json!([
                { "id": next.id, "label": "2027-2028" },
                { "id": first, "label": "2026-2027" },
            ]),
        );
    show(format!("?boekjaar[]={}", next.id))
        .await
        .assert_inertia()
        .has_count("rows", 1)
        .equals("rows.0.description", "Tweede termijn")
        .equals("rows.0.saldo", 30_000)
        .equals("totals", json!({ "debit": 0, "credit": 20_000, "net": -20_000 }))
        .equals("table.facets.boekjaar.picked", json!([next.id]))
        .equals(&format!("table.facets.boekjaar.counts.{first}"), 1)
        .equals(&format!("table.facets.rekening.counts.{debiteuren}"), 1);
    show("?zoek=CONTRACT".to_owned())
        .await
        .assert_inertia()
        .has_count("rows", 1)
        .equals("rows.0.description", "Sponsorcontract");
    show("?dir=desc".to_owned())
        .await
        .assert_inertia()
        .equals("rows.0.description", "Tweede termijn")
        .equals("rows.0.saldo", 30_000);
    // A boekjaar of another vereniging is no option, so it keeps no line.
    show(format!("?boekjaar[]={other}"))
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("rows", 0);

    Ok(())
}
