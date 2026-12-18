// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The begroting per kostenplaats: its versions, the budget report against the realisatie, the
//! Overzicht card and who reads and changes it (docs/ARCHITECTURE.md 4.5).

use std::collections::HashMap;

use app::http::middleware::SignedIn;
use app::models::{
    Account, AuditAction, AuditRecord, Begroting, BegrotingId, Boekjaar, BudgetWarning, Grant, JournalEntry,
    Kostenplaats, KostenplaatsId, NewEntry, NewLine, User, VerenigingId,
};
use laravel::db;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use opencash_money::{Amount, Side, Signed};
use serde_json::{Value, json};

use super::verenigingen::{assert_forbidden, give_role, member, vereniging};

fn session(vereniging: VerenigingId) -> Value {
    let now = laravel::now().timestamp();
    json!({ "signed_in": SignedIn { vereniging, at: now, seen: now } })
}

async fn get(app: &Application, path: &str, vereniging: VerenigingId, user: &User) -> TestResponse {
    app.get(path).acting_as(user).with_session(session(vereniging)).await
}

fn prop(response: &TestResponse, path: &str) -> Value {
    response
        .assert_ok()
        .assert_inertia()
        .prop(path)
        .cloned()
        .unwrap_or(Value::Null)
}

fn cents(cents: i64) -> Amount {
    Amount::new(cents).expect("a positive amount")
}

async fn line(number: &str, side: Side, amount: i64, kostenplaats: KostenplaatsId) -> laravel::Result<NewLine> {
    let account = Account::query()
        .filter(Account::number.eq(number))
        .first_or_fail()
        .await?
        .id;
    let kostenplaats = number.starts_with(['4', '8']).then_some(kostenplaats);
    Ok(NewLine {
        account,
        booking: Signed::new(side, cents(amount)),
        kostenplaats,
        subkostenplaats: None,
        btw_code: None,
        rgs_mutatie: None,
    })
}

/// The books of the tests, in the boekjaar 2026-2027 that holds today.
struct Books {
    algemeen: KostenplaatsId,
    borrel: KostenplaatsId,
    begroting: BegrotingId,
}

/// Posts two entries and a voorlopig begroting:
///
/// | | realised baten | realised lasten | begrote baten | begrote lasten |
/// |---|---|---|---|---|
/// | 100 Algemeen | 500,00 (8000 Contributie) | 0 | 600,00 | 100,00 |
/// | 210 Borrel | 0 | 150,00 (4010 Eten en drinken) | 0 | 120,00 |
/// | Onvoorzien | | | | 50,00 |
async fn books(pen: &User, vereniging: VerenigingId) -> laravel::Result<Books> {
    vereniging
        .scope(async || {
            let algemeen = Kostenplaats::query()
                .filter(Kostenplaats::standard.eq(true))
                .first_or_fail()
                .await?
                .id;
            let borrel = Kostenplaats::seed(vereniging, 210, "Borrel").await?.id;
            let (d, c) = (Side::Debit, Side::Credit);
            for (description, lines) in [
                (
                    "Contributie",
                    vec![
                        line("1100", d, 50_000, algemeen).await?,
                        line("8000", c, 50_000, algemeen).await?,
                    ],
                ),
                (
                    "Borrel",
                    vec![
                        line("4010", d, 15_000, borrel).await?,
                        line("1100", c, 15_000, borrel).await?,
                    ],
                ),
            ] {
                let entry = NewEntry::new(date(2026, 10, 1), description.to_owned(), lines)?;
                JournalEntry::post(pen, "begroting-test", entry).await?;
            }
            let boekjaar = Boekjaar::query().first_or_fail().await?.id;
            let mut begroting = Begroting::add(pen, boekjaar, "Begroting", None).await?;
            let lines = HashMap::from([
                (algemeen, (cents(60_000), cents(10_000))),
                (borrel, (cents(0), cents(12_000))),
            ]);
            begroting.set(pen, &lines, cents(5_000)).await?;

            Ok(Books {
                algemeen,
                borrel,
                begroting: begroting.id,
            })
        })
        .await
}

/// The figures of a row: budgets by version key, realised baten and lasten, verschil and over.
fn figures(row: &Value) -> Value {
    json!({
        "budgets": row["budgets"],
        "baten": row["baten"],
        "lasten": row["lasten"],
        "verschil": row["verschil"],
        "warning": row["warning"],
    })
}

// NOTE: docs/ARCHITECTURE.md 4.5 (owner, 2026-12-15 and 2026-12-16): begroting and realisatie side
// by side per kostenplaats for baten and lasten, with the difference, and Onvoorzien as one line.
#[laravel::test]
async fn the_budget_report_sets_the_begroting_against_the_realisatie(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let key = books.begroting.to_string();

    let report = get(&app, "/rapporten/kostenplaatsen", a, &pen).await;
    assert_eq!(prop(&report, "shown"), json!([key]));
    let rows = prop(&report, "kostenplaatsen");
    assert_eq!(
        figures(&rows[0]),
        json!({ "budgets": { key.as_str(): { "baten": 60_000, "lasten": 10_000 } }, "baten": 50_000, "lasten": 0, "verschil": 0, "warning": null })
    );
    // Borrel spent 150,00 against begrote lasten of 120,00: above 100%, so over budget.
    assert_eq!(
        figures(&rows[1]),
        json!({ "budgets": { key.as_str(): { "baten": 0, "lasten": 12_000 } }, "baten": 0, "lasten": 15_000, "verschil": -3_000, "warning": "over" })
    );
    assert_eq!(
        figures(&prop(&report, "onvoorzien")),
        json!({ "budgets": { key.as_str(): { "baten": 0, "lasten": 5_000 } }, "baten": 0, "lasten": 0, "verschil": 5_000, "warning": null })
    );
    // Realised saldo 350,00 against a begrote saldo of 600,00 less 270,00.
    assert_eq!(
        figures(&prop(&report, "total")),
        json!({ "budgets": { key.as_str(): { "baten": 60_000, "lasten": 27_000 } }, "baten": 50_000, "lasten": 15_000, "verschil": 2_000, "warning": null })
    );

    let csv = get(&app, "/rapporten/kostenplaatsen?formaat=csv", a, &pen).await;
    csv.assert_ok().assert_download("Kostenplaatsen 2026-2027.csv");
    assert_eq!(
        csv.text(),
        "Kostenplaats,Begroting Baten,Begroting Lasten,Realisatie Baten,Realisatie Lasten,Verschil t.o.v. begroting\n\
         Totaal,600.00,270.00,500.00,150.00,20.00\n\
         100 Algemeen,600.00,100.00,500.00,0.00,0.00\n\
         210 Borrel,0.00,120.00,0.00,150.00,-30.00\n\
         Onvoorzien,0.00,50.00,0.00,0.00,50.00\n"
    );
    for format in ["xlsx", "pdf"] {
        get(
            &app,
            &format!("/rapporten/kostenplaatsen?versie=vergelijken&formaat={format}"),
            a,
            &pen,
        )
        .await
        .assert_ok();
    }

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5 (owner, 2026-12-15): voorlopig until the ALV adopts it; then a
// herbegroting can follow, and the report shows both side by side.
#[laravel::test]
async fn a_herbegroting_follows_the_adopted_begroting_and_shows_beside_it(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let boekjaar = a
        .scope(async || Ok(Boekjaar::query().first_or_fail().await?.id))
        .await?;

    // A herbegroting waits until the ALV adopted the begroting.
    app.post("/begrotingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "boekjaar": boekjaar, "name": "Herbegroting" }))
        .await
        .assert_invalid(&["name"]);
    app.put(format!("/begrotingen/{}/vaststelling", books.begroting))
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "adopted_on": "2026-10-15" }))
        .await
        .assert_redirect();
    app.post("/begrotingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "boekjaar": boekjaar, "name": "Herbegroting" }))
        .await
        .assert_redirect();
    let herbegroting = a
        .scope(async || {
            let boekjaar = Boekjaar::query().first_or_fail().await?;
            let versions = Begroting::versions(&boekjaar).await?;
            assert_eq!(versions.iter().map(|v| v.version).collect::<Vec<_>>(), [1, 2]);
            assert_eq!(versions[0].adopted_on, Some(date(2026, 10, 15)));
            let copy = &versions[1];
            assert_eq!(copy.adopted_on, None);
            assert_eq!(copy.onvoorzien, 5_000, "a herbegroting starts as a copy");
            assert_eq!(copy.lines().await?[&books.borrel].lasten, 12_000);
            Ok(copy.id)
        })
        .await?;

    // The adopted begroting never changes; the herbegroting does.
    let change = |id: BegrotingId, lasten: i64, onvoorzien: i64| {
        let (algemeen, borrel) = (books.algemeen.to_string(), books.borrel.to_string());
        app.put(format!("/begrotingen/{id}"))
            .acting_as(&pen)
            .with_session(session(a))
            .json(json!({
                "baten": { algemeen.as_str(): 60_000, borrel.as_str(): 0 },
                "lasten": { algemeen.as_str(): 10_000, borrel.as_str(): lasten },
                "onvoorzien": onvoorzien,
            }))
    };
    change(books.begroting, 99_999, 0).await.assert_invalid(&["begroting"]);
    change(herbegroting, 16_000, 0).await.assert_redirect();

    let compared = get(&app, "/rapporten/kostenplaatsen?versie=vergelijken", a, &pen).await;
    assert_eq!(prop(&compared, "version"), json!("vergelijken"));
    let (first, second) = (books.begroting.to_string(), herbegroting.to_string());
    assert_eq!(prop(&compared, "shown"), json!([first, second]));
    // The difference is with the last version shown: -150,00 against -160,00, and 150,00 of 160,00
    // lasten is past the 80% threshold.
    assert_eq!(
        figures(&prop(&compared, "kostenplaatsen")[1]),
        json!({
            "budgets": { first.as_str(): { "baten": 0, "lasten": 12_000 }, second.as_str(): { "baten": 0, "lasten": 16_000 } },
            "baten": 0, "lasten": 15_000, "verschil": 1_000, "warning": "near",
        })
    );
    let only_first = get(&app, &format!("/rapporten/kostenplaatsen?versie={first}"), a, &pen).await;
    assert_eq!(prop(&only_first, "kostenplaatsen")[1]["verschil"], json!(-3_000));

    // The kostenplaats page follows the version the ALV adopted while the herbegroting is voorlopig.
    let page = get(&app, &format!("/rapporten/kostenplaatsen/{}", books.borrel), a, &pen).await;
    assert_eq!(
        prop(&page, "budget"),
        json!({ "saldo": -12_000, "left": -3_000, "warning": "over" })
    );

    Ok(())
}

#[laravel::test]
async fn the_database_refuses_to_change_an_adopted_begroting(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let id = books.begroting;
    a.scope(async || Begroting::of(&pen, id).await?.adopt(&pen, date(2026, 10, 15)).await)
        .await?;

    let refused = [
        a.scope(async || {
            db::query!("UPDATE begroting_regels SET lasten = 1 WHERE begroting_id = {id}")
                .statement()
                .await
        })
        .await,
        a.scope(async || {
            db::query!("DELETE FROM begroting_regels WHERE begroting_id = {id}")
                .statement()
                .await
        })
        .await,
        a.scope(async || {
            db::query!("UPDATE begrotingen SET onvoorzien = 1 WHERE id = {id}")
                .statement()
                .await
        })
        .await,
        a.scope(async || db::query!("DELETE FROM begrotingen WHERE id = {id}").statement().await)
            .await,
    ];
    for result in refused {
        assert!(result.is_err(), "an adopted begroting never changes");
    }
    let reopened = a
        .scope(async || {
            db::query!("UPDATE begrotingen SET adopted_on = NULL WHERE id = {id}")
                .statement()
                .await
        })
        .await;
    assert!(reopened.is_err(), "the adoption is never taken back");
    // A new data key re-encrypts the name of an adopted version.
    let renamed = a
        .scope(async || {
            db::query!("UPDATE begrotingen SET name = name WHERE id = {id}")
                .statement()
                .await
        })
        .await;
    assert!(renamed.is_ok(), "{renamed:?}");

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5 (owner, 2026-12-16): the penningmeester, the bestuur, the
// kascommissie and the aspirant-penningmeester read every budget; no access per kostenplaats.
#[laravel::test]
async fn every_role_reads_the_begroting_and_only_the_penningmeester_changes_it(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let (readers, lid) = a
        .scope(async || {
            let mut readers = Vec::new();
            for (name, grant) in [
                ("bestuurslid", Grant::Bestuur),
                (
                    "kascommissie",
                    Grant::Kascommissie {
                        appointed_on: date(2026, 10, 1),
                    },
                ),
                ("aspirant", Grant::AspirantPenningmeester),
            ] {
                let user = member(name).await?;
                give_role(&pen, user.id, grant).await?;
                readers.push(user);
            }
            Ok((readers, member("lid").await?))
        })
        .await?;
    let paths = [
        "/settings/begroting".to_owned(),
        "/rapporten/kostenplaatsen".to_owned(),
        format!("/rapporten/kostenplaatsen/{}", books.borrel),
    ];

    for path in &paths {
        get(&app, path, a, &pen).await.assert_ok();
        for reader in &readers {
            get(&app, path, a, reader).await.assert_ok();
        }
        get(&app, path, a, &lid).await.assert_forbidden();
    }
    let page = get(&app, "/settings/begroting", a, &readers[0]).await;
    assert_eq!(prop(&page, "editable"), json!(false));
    assert_eq!(prop(&page, "kostenplaatsen")[1]["saldo"], json!(-12_000));
    assert_eq!(prop(&page, "onvoorzien"), json!(5_000));

    let borrel = books.borrel.to_string();
    for user in readers.iter().chain([&lid]) {
        app.put(format!("/begrotingen/{}", books.begroting))
            .acting_as(user)
            .with_session(session(a))
            .json(json!({ "baten": { borrel.as_str(): 0 }, "lasten": { borrel.as_str(): 1 }, "onvoorzien": 0 }))
            .await
            .assert_forbidden();
        app.put(format!("/begrotingen/{}/vaststelling", books.begroting))
            .acting_as(user)
            .with_session(session(a))
            .json(json!({ "adopted_on": "2026-10-15" }))
            .await
            .assert_forbidden();
    }
    let boekjaar = a
        .scope(async || Ok(Boekjaar::query().first_or_fail().await?.id))
        .await?;
    assert_forbidden(
        a.scope(async || Begroting::add(&readers[0], boekjaar, "Eigen", None).await)
            .await,
    );

    Ok(())
}

#[laravel::test]
async fn another_vereniging_reaches_nothing_of_the_begroting(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let (b, other) = vereniging(&app, "B").await?;
    let borrel = books.borrel.to_string();

    app.put(format!("/begrotingen/{}", books.begroting))
        .acting_as(&other)
        .with_session(session(b))
        .json(json!({ "baten": {}, "lasten": {}, "onvoorzien": 0 }))
        .await
        .assert_not_found();
    app.put(format!("/begrotingen/{}/vaststelling", books.begroting))
        .acting_as(&other)
        .with_session(session(b))
        .json(json!({ "adopted_on": "2026-10-15" }))
        .await
        .assert_not_found();
    get(
        &app,
        &format!("/settings/begroting?versie={}", books.begroting),
        b,
        &other,
    )
    .await
    .assert_not_found();
    get(
        &app,
        &format!("/rapporten/kostenplaatsen?versie={}", books.begroting),
        b,
        &other,
    )
    .await
    .assert_not_found();
    let own = get(&app, "/rapporten/kostenplaatsen", b, &other).await;
    assert_eq!(prop(&own, "versions"), json!([]));

    // B's own begroting cannot hold A's kostenplaats.
    let boekjaar = b
        .scope(async || Ok(Boekjaar::query().first_or_fail().await?.id))
        .await?;
    let version = b
        .scope(async || Ok(Begroting::add(&other, boekjaar, "Begroting", None).await?.id))
        .await?;
    app.put(format!("/begrotingen/{version}"))
        .acting_as(&other)
        .with_session(session(b))
        .json(json!({ "baten": { borrel.as_str(): 0 }, "lasten": { borrel.as_str(): 100 }, "onvoorzien": 0 }))
        .await
        .assert_invalid(&["kostenplaatsen"]);

    Ok(())
}

#[laravel::test]
async fn a_budget_amount_is_never_negative_and_every_change_is_audited(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let borrel = books.borrel.to_string();

    app.put(format!("/begrotingen/{}", books.begroting))
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "baten": { borrel.as_str(): -1 }, "lasten": { borrel.as_str(): 0 }, "onvoorzien": 0 }))
        .await
        .assert_invalid(&[&format!("baten.{borrel}")]);
    app.put(format!("/begrotingen/{}", books.begroting))
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "baten": { borrel.as_str(): 0 }, "lasten": { borrel.as_str(): 0 }, "onvoorzien": -1 }))
        .await
        .assert_invalid(&["onvoorzien"]);
    let id = books.begroting;
    let check = a
        .scope(async || {
            db::query!("UPDATE begroting_regels SET baten = -1 WHERE begroting_id = {id}")
                .statement()
                .await
        })
        .await;
    assert!(check.is_err(), "the database refuses a negative amount");

    let audited = a
        .scope(async || {
            let mut counts = Vec::new();
            for action in [AuditAction::BegrotingAdded, AuditAction::BegrotingChanged] {
                counts.push(
                    AuditRecord::query()
                        .filter(AuditRecord::action.eq(action) & AuditRecord::subject_id.eq(i64::from(id)))
                        .count()
                        .await?,
                );
            }
            Ok(counts)
        })
        .await?;
    assert_eq!(audited, [1, 1]);

    Ok(())
}

// NOTE: #127 (comment): the Overzicht shows the lasten against the begroting; 150,00 of 270,00 is
// 55.5%, shown as 55 because the share rounds down. Borrel is over budget (#391).
#[laravel::test]
async fn the_overzicht_shows_the_lasten_against_the_begroting(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let home = get(&app, "/home", a, &pen).await;
    assert_eq!(prop(&home, "ledger.figures.budget"), Value::Null);

    books(&pen, a).await?;
    let home = get(&app, "/home", a, &pen).await;
    assert_eq!(
        prop(&home, "ledger.figures.budget"),
        json!({ "booked": 15_000, "total": 27_000, "percent": 55, "near": 0, "over": 1 })
    );

    Ok(())
}

// NOTE: the owner's answer on #391: a kostenplaats is near its budget at the threshold of its begrote
// lasten and over budget above 100%; without begrote lasten it gets no warning.
#[test]
fn a_warning_starts_at_the_threshold_and_over_budget_above_100_percent() {
    let (near, over) = (Some(BudgetWarning::Near), Some(BudgetWarning::Over));
    for (begroot, booked, percent, expected) in [
        (10_000, 7_999, 80, None),
        (10_000, 8_000, 80, near),
        (10_000, 8_001, 80, near),
        (10_000, 9_999, 80, near),
        (10_000, 10_000, 80, near),
        (10_000, 10_001, 80, over),
        (10_000, 9_999, 100, None),
        (10_000, 10_000, 100, near),
        (10_000, 99, 1, None),
        (10_000, 100, 1, near),
        // 80% of 3,33 is 2,664: 2,66 is below it, 2,67 at or above it.
        (333, 266, 80, None),
        (333, 267, 80, near),
        (0, 1, 80, None),
        (0, 0, 80, None),
    ] {
        assert_eq!(
            BudgetWarning::of(begroot, booked, percent),
            expected,
            "{booked} of {begroot} at {percent}%"
        );
    }
}

#[test]
fn the_room_of_a_kostenplaats_ends_where_its_warnings_start() {
    for (begroot, booked, percent) in [(10_000, 0, 80), (10_000, 7_000, 80), (333, 100, 80), (10_000, 0, 100)] {
        let (near, over) = BudgetWarning::room(begroot, booked, percent).expect("room left");
        let near = near.expect("below the threshold");
        assert_eq!(BudgetWarning::of(begroot, booked + near - 1, percent), None);
        assert_eq!(
            BudgetWarning::of(begroot, booked + near, percent),
            Some(BudgetWarning::Near)
        );
        assert_eq!(
            BudgetWarning::of(begroot, booked + over, percent),
            Some(BudgetWarning::Near)
        );
        assert_eq!(
            BudgetWarning::of(begroot, booked + over + 1, percent),
            Some(BudgetWarning::Over)
        );
    }
    assert_eq!(
        BudgetWarning::room(10_000, 8_000, 80),
        Some((None, 2_000)),
        "past the threshold"
    );
    assert_eq!(BudgetWarning::room(10_000, 10_001, 80), None, "over budget");
    assert_eq!(BudgetWarning::room(0, 0, 80), None, "no begrote lasten");
}

// NOTE: the owner's answer on #391: one threshold per vereniging, 80% by default, which the
// penningmeester sets under Instellingen, Begroting; every role reads it.
#[laravel::test]
async fn the_penningmeester_sets_the_threshold_and_the_warnings_follow_it(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let (b, other) = vereniging(&app, "B").await?;
    let readers = a
        .scope(async || {
            let mut readers = Vec::new();
            for (name, grant) in [
                ("bestuurslid", Grant::Bestuur),
                (
                    "kascommissie",
                    Grant::Kascommissie {
                        appointed_on: date(2026, 10, 1),
                    },
                ),
                ("aspirant", Grant::AspirantPenningmeester),
            ] {
                let user = member(name).await?;
                give_role(&pen, user.id, grant).await?;
                readers.push(user);
            }
            readers.push(member("lid").await?);
            Ok(readers)
        })
        .await?;
    let set = |user: &User, vereniging: VerenigingId, percent: i64| {
        app.put("/settings/begroting/drempel")
            .acting_as(user)
            .with_session(session(vereniging))
            .json(json!({ "percent": percent }))
    };
    let algemeen = books.algemeen.to_string();
    let room = |response: &TestResponse| prop(response, &format!("budgets.{algemeen}"));

    let page = get(&app, "/settings/begroting", a, &pen).await;
    assert_eq!(prop(&page, "warningPercent"), json!(80));
    // Algemeen has 100,00 begrote lasten and none booked; Borrel is over budget, so the form leaves it out.
    let form = get(&app, "/boekingen/nieuw", a, &pen).await;
    assert_eq!(room(&form), json!({ "near": 8_000, "over": 10_000 }));
    assert_eq!(prop(&form, &format!("budgets.{}", books.borrel)), Value::Null);

    for percent in [0, 101] {
        set(&pen, a, percent).await.assert_invalid(&["percent"]);
    }
    for reader in &readers {
        set(reader, a, 50).await.assert_forbidden();
    }
    set(&pen, a, 100).await.assert_redirect();
    for reader in &readers[..3] {
        let page = get(&app, "/settings/begroting", a, reader).await;
        assert_eq!(prop(&page, "warningPercent"), json!(100));
    }
    get(&app, "/settings/begroting", a, &readers[3])
        .await
        .assert_forbidden();
    let form = get(&app, "/boekingen/nieuw", a, &pen).await;
    assert_eq!(room(&form), json!({ "near": 10_000, "over": 10_000 }));

    // Booking 80,00 more on Algemeen puts it at 80%: near at 80, below a threshold of 81.
    a.scope(async || {
        let lines = vec![
            line("4010", Side::Debit, 8_000, books.algemeen).await?,
            line("1100", Side::Credit, 8_000, books.algemeen).await?,
        ];
        JournalEntry::post(
            &pen,
            "begroting-test",
            NewEntry::new(date(2026, 10, 2), "Zaalhuur".to_owned(), lines)?,
        )
        .await
    })
    .await?;
    for (percent, expected, near) in [(79, json!("near"), 1), (80, json!("near"), 1), (81, Value::Null, 0)] {
        set(&pen, a, percent).await.assert_redirect();
        let report = get(&app, "/rapporten/kostenplaatsen", a, &pen).await;
        assert_eq!(prop(&report, "kostenplaatsen")[0]["warning"], expected, "{percent}%");
        let page = get(&app, &format!("/rapporten/kostenplaatsen/{}", books.algemeen), a, &pen).await;
        assert_eq!(prop(&page, "budget.warning"), expected, "{percent}%");
        let home = get(&app, "/home", a, &pen).await;
        assert_eq!(prop(&home, "ledger.figures.budget.near"), json!(near), "{percent}%");
    }

    // B keeps its own threshold.
    let own = get(&app, "/settings/begroting", b, &other).await;
    assert_eq!(prop(&own, "warningPercent"), json!(80));
    let audited = a
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::BudgetWarningSet))
                .count()
                .await
        })
        .await?;
    assert_eq!(audited, 4);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5 and the owner's answer on #391: approving a declaratie warns, as
// the booking form does, against the budget of the boekjaar the cost lands in.
#[laravel::test]
async fn the_approval_of_a_declaratie_gets_the_budget_room_of_its_boekjaar(app: Application) -> laravel::Result<()> {
    let _disk = laravel::storage::fake("local")?;
    let _queue = laravel::queue::fake();
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let lid = a.scope(async || member("lid").await).await?;
    super::declaraties::submit(&app, a, &lid, 3495, 7)
        .await
        .assert_redirect();
    let page = format!("/declaraties/{}", super::declaraties::last(a).await?.id);

    let shown = get(&app, &page, a, &pen).await;
    assert_eq!(
        prop(&shown, &format!("review.budgets.{}", books.algemeen)),
        json!({ "near": 8_000, "over": 10_000 })
    );
    assert_eq!(prop(&shown, &format!("review.budgets.{}", books.borrel)), Value::Null);
    assert_eq!(prop(&shown, "review.tarieven"), json!({ "hoog": 21, "laag": 9 }));
    Ok(())
}
