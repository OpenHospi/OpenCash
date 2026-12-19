// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The reserves: their purpose and decision, releases and redesignations between them, and the
//! resultaatbestemming that moves the result into them (docs/ARCHITECTURE.md 4.8 and 4.12).

use app::http::middleware::SignedIn;
use app::models::{
    Account, AccountId, AuditAction, AuditRecord, Boekjaar, BoekjaarId, Grant, JournalEntry, Kostenplaats,
    KostenplaatsId, NewEntry, NewLine, ReserveTransfer, Resultaatbestemming, User, VerenigingId, equity,
};
use laravel::db;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};
use opencash_money::{Amount, Side, Signed};
use serde_json::{Value, json};

use super::database::check_now;
use super::verenigingen::{give_role, member, vereniging};

const PAGE: &str = "/rapporten/reserves";

fn session(vereniging: VerenigingId) -> Value {
    let now = laravel::now().timestamp();
    json!({ "signed_in": SignedIn { vereniging, at: now, seen: now } })
}

async fn get(app: &Application, vereniging: VerenigingId, user: &User) -> TestResponse {
    app.get(PAGE).acting_as(user).with_session(session(vereniging)).await
}

fn prop(response: &TestResponse, path: &str) -> Value {
    response
        .assert_ok()
        .assert_inertia()
        .prop(path)
        .cloned()
        .unwrap_or(Value::Null)
}

/// Returns the row of the reserve with account number `number` on the page.
fn reserve(response: &TestResponse, number: &str) -> Value {
    prop(response, "reserves")
        .as_array()
        .and_then(|reserves| reserves.iter().find(|reserve| reserve["number"] == number).cloned())
        .expect("the reserve is listed")
}

async fn account(number: &str) -> laravel::Result<AccountId> {
    Ok(Account::query()
        .filter(Account::number.eq(number))
        .first_or_fail()
        .await?
        .id)
}

async fn line(number: &str, side: Side, cents: i64, kostenplaats: Option<KostenplaatsId>) -> laravel::Result<NewLine> {
    Ok(NewLine {
        account: account(number).await?,
        booking: Signed::new(side, Amount::new(cents).expect("a positive amount")),
        kostenplaats,
        subkostenplaats: None,
        btw_code: None,
        rgs_mutatie: None,
        relatie: None,
    })
}

/// The books of the tests, in the boekjaar 2026-2027:
///
/// | entry | debit | credit |
/// |---|---|---|
/// | Reservering lustrum | 1100 1.000,00 | 0510 Bestemmingsreserve lustrum 1.000,00 |
/// | Contributie | 1100 500,00 | 8000 Contributie 500,00 (100 Algemeen) |
/// | Lustrumdiner | 4010 150,00 (210 Lustrum) | 1100 150,00 |
///
/// The result is 350,00.
struct Books {
    boekjaar: BoekjaarId,
    lustrum: KostenplaatsId,
    algemene: AccountId,
    bestemming: AccountId,
}

async fn books(pen: &User, vereniging: VerenigingId) -> laravel::Result<Books> {
    vereniging
        .scope(async || {
            let algemeen = Kostenplaats::query()
                .filter(Kostenplaats::standard.eq(true))
                .first_or_fail()
                .await?
                .id;
            let lustrum = Kostenplaats::seed(vereniging, 210, "Lustrum").await?.id;
            let (d, c) = (Side::Debit, Side::Credit);
            for (description, lines) in [
                (
                    "Reservering lustrum",
                    vec![
                        line("1100", d, 100_000, None).await?,
                        line("0510", c, 100_000, None).await?,
                    ],
                ),
                (
                    "Contributie",
                    vec![
                        line("1100", d, 50_000, None).await?,
                        line("8000", c, 50_000, Some(algemeen)).await?,
                    ],
                ),
                (
                    "Lustrumdiner",
                    vec![
                        line("4010", d, 15_000, Some(lustrum)).await?,
                        line("1100", c, 15_000, None).await?,
                    ],
                ),
            ] {
                let entry = NewEntry::new(date(2026, 10, 1), description.to_owned(), lines)?;
                JournalEntry::post(pen, "reserves-test", entry).await?;
            }

            Ok(Books {
                boekjaar: Boekjaar::query().first_or_fail().await?.id,
                lustrum,
                algemene: account("0500").await?,
                bestemming: account("0510").await?,
            })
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

/// Returns the account number, the amount (debit positive) and the RGS mutatie of each line of
/// the entry `entry`, by account number.
async fn lines(vereniging: VerenigingId, entry: i64) -> laravel::Result<Vec<(String, i64, Option<String>)>> {
    vereniging
        .scope(async || {
            db::query!(
                "SELECT a.number, l.amount, l.rgs_mutatie FROM journal_lines l
                   JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
                  WHERE l.journal_entry_id = {entry} ORDER BY a.number"
            )
            .select_as::<(String, i64, Option<String>)>()
            .await
        })
        .await
}

// NOTE: docs/ARCHITECTURE.md 4.5 and decision on #108 (2026-12-19): every role that reads the
// books reads the reserves; only the penningmeester changes them.
#[laravel::test]
async fn every_ledger_role_reads_the_reserves_and_only_the_penningmeester_changes_them(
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

    let page = get(&app, a, &pen).await;
    page.assert_inertia().component("Rapporten/Reserves");
    assert_eq!(prop(&page, "canEdit"), json!(true));
    for reader in &readers {
        let page = get(&app, a, reader).await;
        assert_eq!(prop(&page, "canEdit"), json!(false));
        assert_eq!(prop(&page, "kostenplaatsen"), json!([]));
    }
    get(&app, a, &lid).await.assert_forbidden();

    for user in readers.iter().chain([&lid]) {
        app.put(format!("{PAGE}/{}", books.bestemming))
            .acting_as(user)
            .with_session(session(a))
            .json(json!({ "purpose": "Lustrum", "decided_by": "alv", "decided_on": "2026-10-01" }))
            .await
            .assert_forbidden();
        app.post(format!("{PAGE}/{}/overboeking", books.bestemming))
            .acting_as(user)
            .with_session(session(a))
            .json(json!({
                "to": books.algemene,
                "cents": 100,
                "reason": "Vrijval",
                "decided_by": "alv",
                "decided_on": "2026-10-02",
            }))
            .await
            .assert_forbidden();
        app.post(format!("/jaarafsluiting/{}/resultaatbestemming", books.boekjaar))
            .acting_as(user)
            .with_session(session(a))
            .json(json!({ "added": {}, "withdrawn": {} }))
            .await
            .assert_forbidden();
    }

    Ok(())
}

#[laravel::test]
async fn the_penningmeester_records_the_purpose_and_decision_of_a_reserve(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let body = json!({
        "purpose": "Het lustrum in 2028",
        "decided_by": "alv",
        "decided_on": "2026-10-01",
        "kostenplaats": books.lustrum,
    });

    app.put(format!("{PAGE}/{}", books.bestemming))
        .acting_as(&pen)
        .with_session(session(a))
        .json(body.clone())
        .await
        .assert_redirect();
    let lustrum = reserve(&get(&app, a, &pen).await, "0510");
    assert_eq!(
        lustrum["decided"],
        json!({
            "purpose": "Het lustrum in 2028",
            "by": "alv",
            "on": "2026-10-01",
            "kostenplaats": books.lustrum.to_string(),
        })
    );
    assert_eq!(lustrum["balance"], json!(100_000));
    assert_eq!(audited(a, AuditAction::ReserveSet).await?, 1);
    // The purpose is stored encrypted.
    let stored = a
        .scope(async || db::query!("SELECT purpose FROM reserves").scalar::<Vec<u8>>().await)
        .await?
        .expect("a reserve row");
    assert!(!stored.windows(7).any(|bytes| bytes == b"lustrum"));

    // A changed decision replaces the first.
    app.put(format!("{PAGE}/{}", books.bestemming))
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "purpose": "Lustrum", "decided_by": "bestuur", "decided_on": "2026-11-01" }))
        .await
        .assert_redirect();
    let lustrum = reserve(&get(&app, a, &pen).await, "0510");
    assert_eq!(lustrum["decided"]["by"], json!("bestuur"));
    assert_eq!(lustrum["decided"]["kostenplaats"], Value::Null);
    let rows = a
        .scope(async || db::query!("SELECT count(*) FROM reserves").scalar::<i64>().await)
        .await?;
    assert_eq!(rows, Some(1));

    // An account outside the eigen vermogen is no reserve, and the fields are required.
    let bank = a.scope(async || account("1100").await).await?;
    app.put(format!("{PAGE}/{bank}"))
        .acting_as(&pen)
        .with_session(session(a))
        .json(body)
        .await
        .assert_not_found();
    app.put(format!("{PAGE}/{}", books.bestemming))
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "purpose": "", "decided_by": "alv", "decided_on": "2026-10-01" }))
        .await
        .assert_invalid(&["purpose"]);
    app.put(format!("{PAGE}/{}", books.bestemming))
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "purpose": "Lustrum", "decided_by": "raad", "decided_on": "2026-10-01" }))
        .await
        .assert_client_error();

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.8 and BW 2:378 lid 1 onder b: a release moves the amount between two
// reserves on the decision date, apart from the result.
#[laravel::test]
async fn a_release_moves_the_amount_to_the_algemene_reserve_outside_the_result(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let path = format!("{PAGE}/{}/overboeking", books.bestemming);
    let release = |to: AccountId, cents: i64| {
        json!({
            "to": to,
            "cents": cents,
            "reason": "Het lustrum gaat niet door",
            "decided_by": "alv",
            "decided_on": "2026-11-15",
        })
    };

    for refused in [100_001, 0] {
        app.post(&path)
            .acting_as(&pen)
            .with_session(session(a))
            .json(release(books.algemene, refused))
            .await
            .assert_invalid(&["cents"]);
    }
    app.post(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .json(release(books.bestemming, 100))
        .await
        .assert_invalid(&["to"]);
    app.post(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .json(release(books.algemene, 40_000))
        .await
        .assert_redirect();
    a.scope(async || check_now().await).await?;

    let transfer = a.scope(async || ReserveTransfer::query().first_or_fail().await).await?;
    assert_eq!(
        lines(a, transfer.journal_entry_id.into()).await?,
        vec![
            ("0500".to_owned(), -40_000, Some("BEivOvrAlrOve".to_owned())),
            ("0510".to_owned(), 40_000, Some("BEivBerBerOad".to_owned())),
        ]
    );
    let page = get(&app, a, &pen).await;
    let transfers = prop(&page, "transfers");
    assert_eq!(transfers[0]["kind"], json!("vrijval"));
    assert_eq!(transfers[0]["cents"], json!(40_000));
    assert_eq!(transfers[0]["reason"], json!("Het lustrum gaat niet door"));
    assert_eq!(
        reserve(&page, "0510")["movements"][0],
        json!({
            "year": "2026-2027",
            "open": true,
            "begin": 0,
            "added": 100_000,
            "withdrawn": 0,
            "moved": -40_000,
            "end": 60_000,
        })
    );
    assert_eq!(reserve(&page, "0500")["movements"][0]["moved"], json!(40_000));
    assert_eq!(audited(a, AuditAction::ReserveTransferred).await?, 1);
    // The result of the boekjaar stays 350,00.
    let boekjaar = a.scope(async || Boekjaar::query().first_or_fail().await).await?;
    let rows = a.scope(async || equity(&boekjaar).await).await?;
    let result = rows.last().expect("the result row");
    assert_eq!(
        (result.movement.added.get(), result.movement.end.get()),
        (35_000, 35_000)
    );

    Ok(())
}

#[laravel::test]
async fn a_redesignation_to_a_new_reserve_adds_the_bestemmingsreserve_first(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;

    app.post(format!("{PAGE}/{}/overboeking", books.bestemming))
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({
            "number": "0525",
            "name": "Bestemmingsreserve nieuwe tap",
            "purpose": "Een nieuwe tap",
            "cents": 25_000,
            "reason": "Het lustrumgeld gaat deels naar de tap",
            "decided_by": "bestuur",
            "decided_on": "2026-11-15",
        }))
        .await
        .assert_redirect();
    a.scope(async || check_now().await).await?;

    let page = get(&app, a, &pen).await;
    let tap = reserve(&page, "0525");
    assert_eq!(tap["balance"], json!(25_000));
    assert_eq!(tap["decided"]["purpose"], json!("Een nieuwe tap"));
    assert_eq!(prop(&page, "transfers")[0]["kind"], json!("herbestemming"));
    let transfer = a.scope(async || ReserveTransfer::query().first_or_fail().await).await?;
    assert_eq!(
        lines(a, transfer.journal_entry_id.into()).await?,
        vec![
            ("0510".to_owned(), 25_000, Some("BEivBerBerOad".to_owned())),
            ("0525".to_owned(), -25_000, Some("BEivBerBerTad".to_owned())),
        ]
    );

    Ok(())
}

// NOTE: BW 2:373 lid 1 and docs/ARCHITECTURE.md 4.8: the resultaatbestemming moves the result into
// the reserves; OpenCash proposes the withdrawal for the costs on the reserve's kostenplaats.
#[laravel::test]
async fn the_resultaatbestemming_withdraws_the_reserve_costs_and_books_the_rest_to_the_algemene_reserve(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    app.put(format!("{PAGE}/{}", books.bestemming))
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({
            "purpose": "Lustrum",
            "decided_by": "alv",
            "decided_on": "2026-10-01",
            "kostenplaats": books.lustrum,
        }))
        .await
        .assert_redirect();
    let boekjaar = a.scope(async || Boekjaar::query().first_or_fail().await).await?;
    let proposal = a.scope(async || Resultaatbestemming::propose(&boekjaar).await).await?;
    assert_eq!(proposal.result.get(), 35_000);
    let lustrum = proposal
        .lines
        .iter()
        .find(|line| line.account == books.bestemming)
        .expect("a line for the lustrum reserve");
    assert_eq!((lustrum.added.get(), lustrum.withdrawn.get()), (0, 15_000));
    assert_eq!(proposal.rest_to, Some(books.algemene));

    let page = app
        .get("/jaarafsluiting")
        .acting_as(&pen)
        .with_session(session(a))
        .await;
    let shown = prop(&page, "bestemming");
    assert_eq!(shown["result"], json!(35_000));
    assert!(
        shown["lines"]
            .as_array()
            .is_some_and(|lines| lines.iter().any(|line| line["withdrawn"] == json!(15_000)))
    );
    assert_eq!(shown["entry"], Value::Null);

    let path = format!("/jaarafsluiting/{}/resultaatbestemming", books.boekjaar);
    let key = books.bestemming.to_string();
    app.post(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "added": {}, "withdrawn": { key.as_str(): -1 } }))
        .await
        .assert_client_error();
    app.post(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "added": {}, "withdrawn": { key.as_str(): 15_000 } }))
        .await
        .assert_redirect();
    a.scope(async || check_now().await).await?;

    let entry = a
        .scope(async || {
            db::query!("SELECT journal_entry_id FROM resultaatbestemmingen")
                .scalar::<i64>()
                .await
        })
        .await?
        .expect("a resultaatbestemming");
    assert_eq!(
        lines(a, entry).await?,
        vec![
            ("0500".to_owned(), -50_000, Some("BEivOvrAlrAvh".to_owned())),
            ("0510".to_owned(), 15_000, Some("BEivBerBerOad".to_owned())),
            ("0590".to_owned(), 35_000, Some("BEivOreRvhAll".to_owned())),
        ]
    );
    let booked_on = a
        .scope(async || {
            db::query!("SELECT booked_on FROM journal_entries WHERE id = {entry}")
                .scalar::<Date>()
                .await
        })
        .await?;
    assert_eq!(booked_on, Some(date(2027, 8, 31)));
    assert_eq!(audited(a, AuditAction::ResultaatbestemmingBooked).await?, 1);
    let page = app
        .get("/jaarafsluiting")
        .acting_as(&pen)
        .with_session(session(a))
        .await;
    assert_eq!(prop(&page, "bestemming")["entry"], json!(entry));

    // The reserve took the costs, the algemene reserve the rest, and the result is appropriated in
    // full; the result itself stays 350,00.
    let rows = a.scope(async || equity(&boekjaar).await).await?;
    let figures: Vec<(&str, i64, i64, i64, i64)> = rows
        .iter()
        .map(|row| {
            let m = row.movement;
            (
                row.number.as_str(),
                m.begin.get(),
                m.added.get(),
                m.withdrawn.get(),
                m.end.get(),
            )
        })
        .collect();
    assert_eq!(
        figures,
        vec![
            ("0500", 0, 50_000, 0, 50_000),
            ("0510", 0, 100_000, 15_000, 85_000),
            ("", 0, 35_000, 35_000, 0),
        ]
    );

    // A second resultaatbestemming of the same boekjaar is refused.
    app.post(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "added": {}, "withdrawn": {} }))
        .await
        .assert_invalid(&["bestemming"]);

    Ok(())
}

#[laravel::test]
async fn another_vereniging_reaches_nothing_of_the_reserves(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let (b, other) = vereniging(&app, "B").await?;
    let (own, own_bestemming) = b
        .scope(async || Ok((account("0500").await?, account("0510").await?)))
        .await?;

    app.put(format!("{PAGE}/{}", books.bestemming))
        .acting_as(&other)
        .with_session(session(b))
        .json(json!({ "purpose": "Overname", "decided_by": "alv", "decided_on": "2026-10-01" }))
        .await
        .assert_not_found();
    app.post(format!("{PAGE}/{}/overboeking", books.bestemming))
        .acting_as(&other)
        .with_session(session(b))
        .json(json!({
            "to": own,
            "cents": 100,
            "reason": "Overname",
            "decided_by": "alv",
            "decided_on": "2026-10-02",
        }))
        .await
        .assert_not_found();
    app.post(format!("{PAGE}/{own_bestemming}/overboeking"))
        .acting_as(&other)
        .with_session(session(b))
        .json(json!({
            "to": books.algemene,
            "cents": 100,
            "reason": "Overname",
            "decided_by": "alv",
            "decided_on": "2026-10-02",
        }))
        .await
        .assert_client_error();
    app.post(format!("/jaarafsluiting/{}/resultaatbestemming", books.boekjaar))
        .acting_as(&other)
        .with_session(session(b))
        .json(json!({ "added": {}, "withdrawn": {} }))
        .await
        .assert_not_found();
    // B's reserve cannot name A's kostenplaats, and B's page holds none of A's figures.
    app.put(format!("{PAGE}/{own_bestemming}"))
        .acting_as(&other)
        .with_session(session(b))
        .json(json!({
            "purpose": "Eigen",
            "decided_by": "alv",
            "decided_on": "2026-10-01",
            "kostenplaats": books.lustrum,
        }))
        .await
        .assert_client_error();
    let page = get(&app, b, &other).await;
    assert!(
        prop(&page, "reserves")
            .as_array()
            .is_some_and(|reserves| reserves.iter().all(|reserve| reserve["balance"] == json!(0)))
    );
    assert_eq!(prop(&page, "transfers"), json!([]));

    Ok(())
}
