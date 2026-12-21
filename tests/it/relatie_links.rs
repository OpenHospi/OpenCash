// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The sources that name a relatie by themselves: a declaratie and its payout, a bank line from a
//! known or a new IBAN, and the retention schedule that takes a relatie with its last line (#973).

use app::models::relatie::open_items;
use app::models::{
    BankLine, JournalEntry, JournalLine, NewEntry, NewLine, Open, Relatie, RelatieForm, RelatieId, RelatieKind, User,
    VerenigingId, typed_iban,
};
use laravel::queue;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use opencash_money::Cents;
use serde_json::{Value, json};

use super::bank_import::{Line, by_iban, camt, iban, number, register, upload};
use super::database::check_now;
use super::declaraties::{DECLARATIES, account, get, last, post, prop, submit};
use super::retention::{boekjaar_exists, books, run_on};
use super::roles::Cast;
use super::verenigingen::vereniging;

/// Finds the waiting bank line of `cents`.
async fn line_of(a: VerenigingId, cents: i64) -> laravel::Result<BankLine> {
    a.scope(async || {
        BankLine::query()
            .filter(BankLine::cents.eq(Cents::new(cents)?))
            .first_or_fail()
            .await
    })
    .await
}

/// Returns the open items of `a` today per relatie.
async fn open(a: VerenigingId) -> laravel::Result<std::collections::HashMap<Option<RelatieId>, Open>> {
    a.scope(async || open_items(a, date(2026, 12, 31)).await).await
}

/// Adds a sponsor with the synthetic IBAN `number` as `pen`.
async fn sponsor(a: VerenigingId, pen: &User, name: &str, number: u64) -> laravel::Result<RelatieId> {
    let iban = typed_iban(&iban(number)).expect("a synthetic IBAN with a valid check");
    a.scope(async || {
        let form = RelatieForm {
            name,
            kind: RelatieKind::Sponsor,
            iban: Some(&iban),
        };
        Ok(Relatie::add(pen, form).await?.id)
    })
    .await
}

// NOTE: #973 (owner, 2026-12-19): declaraties and their payouts link to the member's relatie, so
// the payout's bank line nets the item by itself; one relatie per member.
#[laravel::test]
async fn a_declaratie_and_its_payout_name_the_members_relatie(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let (cost, payable) = (account(a, "4010").await?, account(a, "1410").await?);
    for cents in [3495, 1250] {
        submit(&app, a, &cast.lid, cents, 7).await.assert_redirect();
        let declaratie = last(a).await?;
        post(
            &app,
            a,
            &cast.pen,
            &format!("{DECLARATIES}/{}/goedkeuring", declaratie.id),
            json!({ "account": cost, "kind": "aankoop", "kostenplaats": super::declaraties::algemeen(a).await? }),
        )
        .await
        .assert_redirect();
    }
    check_now().await?;
    let relatie = a
        .scope(async || {
            Relatie::query()
                .filter(Relatie::user_id.eq(cast.lid.id))
                .first_or_fail()
                .await
        })
        .await?;
    assert_eq!(relatie.kind, RelatieKind::Lid);
    assert_eq!(
        a.scope(async || Relatie::query().count().await).await?,
        1,
        "one relatie per member"
    );
    assert_eq!(
        open(a).await?.get(&Some(relatie.id)),
        Some(&Open {
            receivable: 0,
            payable: 4_745
        })
    );

    register(&app, a, &cast.pen, 1).await.assert_redirect();
    upload(
        &app,
        a,
        &cast.pen,
        camt(
            &by_iban(&iban(1)),
            100_000,
            "2026-10-05",
            "2026-10-07",
            &[Line(-3495, "REF-0001", "Synthetisch Lid", 7, "Declaratie")],
            "EUR",
        ),
    )
    .await
    .assert_redirect();
    let waiting = get(&app, a, &cast.pen, "/te-verwerken").await;
    let proposal = &prop(&waiting, "lines")[0]["proposal"];
    assert_eq!(proposal["account"], json!(payable));
    assert_eq!(proposal["relatie"], json!(relatie.id));

    let line = line_of(a, -3495).await?;
    post(
        &app,
        a,
        &cast.pen,
        &format!("/te-verwerken/{}/boeking", line.id),
        json!({
            "account": payable,
            "description": "Declaratie",
            "declaratie": proposal["declaratie"],
            "relatie": relatie.id.to_string(),
        }),
    )
    .await
    .assert_redirect();
    check_now().await?;
    assert_eq!(
        open(a).await?.get(&Some(relatie.id)),
        Some(&Open {
            receivable: 0,
            payable: 1_250
        })
    );

    Ok(())
}

// NOTE: #973 (owner, 2026-12-19): a bank line whose IBAN matches an open item's relatie takes that
// relatie; an unknown IBAN proposes a new relatie with the bank's counterparty name, made with
// one click; a relatie stays off an account without open items.
#[laravel::test]
async fn a_bank_line_takes_the_relatie_of_its_iban_or_makes_one(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let (a, pen) = vereniging(&app, "A").await?;
    let session = super::documents::session(a);
    let (debiteuren, sponsoring) = (number(a, "1200").await?, number(a, "8200").await?);
    let fietsenmaker = sponsor(a, &pen, "Sponsor Fietsenmaker", 9).await?;
    let book = async |lines: Value| {
        app.post("/boekingen")
            .acting_as(&pen)
            .with_session(session.clone())
            .json(
                json!({ "kind": "memoriaal", "date": "2026-10-01", "description": "Sponsorcontract", "lines": lines }),
            )
            .await
            .assert_redirect_to("/boekingen");
    };
    book(json!([
        { "account": debiteuren, "debit": "50000", "relatie": fietsenmaker.to_string() },
        { "account": sponsoring, "credit": "50000" },
    ]))
    .await;

    register(&app, a, &pen, 1).await.assert_redirect();
    upload(
        &app,
        a,
        &pen,
        camt(
            &by_iban(&iban(1)),
            100_000,
            "2026-10-05",
            "2026-10-07",
            &[
                Line(50_000, "REF-0001", "Fietsenmaker BV", 9, "Sponsorcontract"),
                Line(2_500, "REF-0002", "Drukkerij De Letter", 11, "Advertentie"),
                Line(1_000, "REF-0003", "Fietsenmaker BV", 9, "Borrel"),
            ],
            "EUR",
        ),
    )
    .await
    .assert_redirect();
    let waiting = app
        .get("/te-verwerken")
        .acting_as(&pen)
        .with_session(session.clone())
        .await;
    let lines = waiting.assert_ok().assert_inertia().page().props["lines"].clone();
    let shown = |cents: i64| {
        lines
            .as_array()
            .and_then(|lines| lines.iter().find(|line| line["cents"] == cents))
            .cloned()
            .unwrap_or(Value::Null)
    };
    assert_eq!(shown(50_000)["proposal"]["account"], json!(debiteuren));
    assert_eq!(shown(50_000)["proposal"]["relatie"], json!(fietsenmaker));
    assert_eq!(
        shown(2_500)["proposal"],
        Value::Null,
        "an unknown IBAN proposes nothing"
    );

    let process = async |cents: i64, body: Value| {
        let line = line_of(a, cents).await.expect("the line was imported");
        app.post(format!("/te-verwerken/{}/boeking", line.id))
            .acting_as(&pen)
            .with_session(session.clone())
            .json(body)
            .await
    };
    process(
        1_000,
        json!({ "account": sponsoring, "description": "Borrel", "relatie": fietsenmaker.to_string() }),
    )
    .await
    .assert_invalid_messages(&[("lines.0.relatie", "relatie")]);
    process(
        50_000,
        json!({ "account": debiteuren, "description": "Sponsorcontract", "relatie": fietsenmaker.to_string() }),
    )
    .await
    .assert_redirect();
    process(
        2_500,
        json!({ "account": debiteuren, "description": "Advertentie", "new_relatie": true }),
    )
    .await
    .assert_redirect();
    a.scope(check_now).await?;

    let open = open(a).await?;
    assert!(
        open.get(&Some(fietsenmaker)).is_none_or(|open| open.settled()),
        "{open:?}"
    );
    let drukkerij = a
        .scope(async || {
            for relatie in Relatie::query().get().await? {
                if relatie.decrypt_name().await? == "Drukkerij De Letter" {
                    return Ok(relatie);
                }
            }
            Err(laravel::Error::msg("no relatie for the new IBAN"))
        })
        .await?;
    assert_eq!(drukkerij.kind, RelatieKind::Overig);
    assert_eq!(a.scope(async || drukkerij.decrypt_iban().await).await?, Some(iban(11)));
    assert_eq!(
        open.get(&Some(drukkerij.id)),
        Some(&Open {
            receivable: -2_500,
            payable: 0
        })
    );

    Ok(())
}

// NOTE: AVG art. 5 lid 1 onder e and #973: when the retention schedule erases the last line of a
// relatie without a user, the relatie goes too; a member's relatie and an unused one stay.
#[laravel::test]
async fn the_retention_schedule_takes_a_relatie_with_its_last_line(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let _queue = queue::fake();
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&app, a, &pen).await?;
    let gone = sponsor(a, &pen, "Sponsor Fietsenmaker", 9).await?;
    let unused = sponsor(a, &pen, "Sponsor Zonder Boeking", 10).await?;
    let member = a
        .scope(async || {
            let member = super::verenigingen::member("lid").await?;
            Relatie::for_user(&pen, &member).await
        })
        .await?;
    a.scope(async || {
        let (debiteuren, sponsoring) = (number(a, "1200").await?, number(a, "8200").await?);
        let line = |account, side, relatie| NewLine {
            relatie,
            ..super::journal::line(account, side, 10_000)
        };
        for relatie in [gone, member] {
            let entry = NewEntry::new(
                date(2026, 10, 2),
                "Vordering".into(),
                vec![
                    line(debiteuren, opencash_money::Side::Debit, Some(relatie)),
                    line(sponsoring, opencash_money::Side::Credit, None),
                ],
            )?;
            JournalEntry::post(&pen, "test", entry).await?;
        }
        check_now().await
    })
    .await?;

    for on in [date(2035, 5, 31), date(2035, 8, 24), date(2035, 9, 1)] {
        run_on(&app, on).await?;
    }
    assert!(!boekjaar_exists(a, books.first).await?, "the first boekjaar is erased");
    a.scope(async || {
        assert_eq!(
            JournalLine::query()
                .filter(JournalLine::relatie_id.is_not_null())
                .count()
                .await?,
            0
        );
        let left: Vec<RelatieId> = Relatie::query().get().await?.into_iter().map(|r| r.id).collect();
        assert!(!left.contains(&gone), "the relatie went with its last line");
        assert!(left.contains(&member), "a member's relatie stays with the member");
        assert!(left.contains(&unused), "a relatie that never had a line stays");
        Ok(())
    })
    .await
}
