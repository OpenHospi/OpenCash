// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::http::middleware::SignedIn;
use app::models::report::{self, Selection};
use app::models::{
    AuditAction, AuditRecord, Boekjaar, Document, Grant, JournalEntry, JournalLine, Length, NewEntry, PostingError,
    Role, User, VerenigingId,
};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use opencash_money::Side;
use serde_json::{Value, json};

use super::database::check_now;
use super::documents::pdf;
use super::journal::{SOURCE, account, line};
use super::verenigingen::{give_role, member, vereniging};
use opencash_money::Cents;

fn session(vereniging: VerenigingId) -> Value {
    let now = laravel::now().timestamp();
    json!({ "signed_in": SignedIn { vereniging, at: now, seen: now } })
}

/// The saldi of a balanced beginbalans, each on the account's own side; 1410 stands on its other
/// side, and 1200 is left empty.
async fn saldi() -> laravel::Result<Value> {
    let mut saldi = Vec::new();
    for (number, cents) in [
        ("0100", json!("150000")),
        ("0110", json!("50000")),
        ("1000", json!("18000")),
        ("1100", json!("905617")),
        ("1200", json!("")),
        ("1410", json!("-100000")),
        ("0500", json!("500000")),
        ("0510", json!("300000")),
        ("0520", json!("323617")),
    ] {
        saldi.push(json!({ "account": account(number).await?.to_string(), "cents": cents }));
    }

    Ok(json!({ "saldi": saldi }))
}

async fn with_role(pen: &User, name: &str, grant: Grant) -> laravel::Result<User> {
    let holder = member(name).await?;
    give_role(pen, holder.id, grant).await?;

    Ok(holder)
}

/// An opening entry of the first boekjaar, 2026-09-01, of one line pair.
pub(crate) async fn opening(debit: &str, credit: &str) -> laravel::Result<NewEntry> {
    let lines = vec![
        line(account(debit).await?, Side::Debit, 1_000),
        line(account(credit).await?, Side::Credit, 1_000),
    ];

    Ok(NewEntry::new(date(2026, 9, 1), "Beginbalans".to_owned(), lines)?.opening())
}

// NOTE: RGS 3.9: the level-5 code Beg is "Beginbalans (overname eindsaldo vorig jaar)", so each
// reserve opens with its own saldo (BW 2:378 lid 1).
#[laravel::test]
async fn the_penningmeester_posts_the_beginbalans_as_one_opening_entry(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let body = a.scope(saldi).await?;

    app.post("/beginbalans")
        .acting_as(&pen)
        .with_session(session(a))
        .json(body)
        .await
        .assert_redirect_to("/beginbalans");

    a.scope(async || {
        check_now().await?;
        let entry = JournalEntry::query().first_or_fail().await?;
        assert!(entry.opening);
        assert_eq!(entry.booked_on, date(2026, 9, 1));
        assert_eq!(entry.decrypt_description().await?, "Beginbalans 2026-2027");
        let mut lines = Vec::new();
        for line in JournalLine::query()
            .filter(JournalLine::journal_entry_id.eq(entry.id))
            .order_by(JournalLine::id)
            .get()
            .await?
        {
            let number = app::models::Account::query()
                .filter(app::models::Account::id.eq(line.account_id))
                .first_or_fail()
                .await?
                .number;
            lines.push((number, line.amount.get(), line.rgs_mutatie));
        }
        let beg = |code: &str| Some(code.to_owned());
        assert_eq!(
            lines,
            [
                ("0100".to_owned(), 150_000, beg("BMvaBeiVvpBeg")),
                ("0110".to_owned(), -50_000, beg("BMvaBeiCaeBeg")),
                ("1000".to_owned(), 18_000, None),
                ("1100".to_owned(), 905_617, None),
                ("1410".to_owned(), 100_000, None),
                ("0500".to_owned(), -500_000, beg("BEivOvrAlrBeg")),
                ("0510".to_owned(), -300_000, beg("BEivBerBerBeg")),
                ("0520".to_owned(), -323_617, beg("BEivBerBerBeg")),
            ]
        );
        let actions: Vec<_> = AuditRecord::query()
            .get()
            .await?
            .into_iter()
            .map(|record| (record.action, record.source))
            .collect();
        assert!(actions.contains(&(AuditAction::JournalEntryPosted, Some("POST /beginbalans".to_owned()))));

        // The Grootboek opens each account with its beginbalans, not with a line of the boekjaar.
        let boekjaar = Boekjaar::query().first_or_fail().await?;
        let lustrum = account("0510").await?;
        let whole = Selection::whole(&boekjaar);
        assert_eq!(report::opening(&boekjaar, lustrum, &whole).await?.get(), -300_000);
        assert!(
            report::account_lines(&boekjaar, lustrum, &whole, Cents::new(-300_000)?)
                .await?
                .is_empty()
        );

        Ok(())
    })
    .await?;

    app.get("/beginbalans")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Beginbalans/Show")
        .equals("canEnter", false)
        .equals("entry.number", "2026-0001")
        .has_count("saldi", 8)
        .equals("saldi.1.number", "0110")
        .equals("saldi.1.cents", 50_000)
        .equals("saldi.1.credit", true)
        .equals("saldi.7.number", "1410")
        .equals("saldi.7.cents", -100_000)
        // The debit lines above: 1.500,00 + 180,00 + 9.056,17 + 1.000,00, equal to the credit lines.
        .equals("total", 1_173_617);
    app.get("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("beginbalans", true);

    Ok(())
}

#[laravel::test]
async fn the_form_offers_every_enabled_balans_account_at_zero(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    app.get("/beginbalans")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Beginbalans/Show")
        .equals("canEnter", true)
        .equals("entry", Value::Null)
        .equals("boekjaar.date", "2026-09-01")
        .satisfies("saldi", |saldi: Vec<Value>| {
            !saldi.is_empty()
                && saldi.iter().all(|saldo| {
                    saldo["cents"] == 0
                        && saldo["number"]
                            .as_str()
                            .is_some_and(|n| n.starts_with(['0', '1', '2', '3']))
                })
                && !saldi.iter().any(|saldo| saldo["number"] == "4000")
        });

    Ok(())
}

#[laravel::test]
async fn an_unbalanced_or_empty_beginbalans_is_refused_and_nothing_is_stored(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (kas, bank) = a
        .scope(async || Ok((account("1000").await?.to_string(), account("0500").await?.to_string())))
        .await?;

    for (body, error) in [
        (
            json!({ "saldi": [{ "account": kas, "cents": "1000" }, { "account": bank, "cents": "999" }] }),
            "unbalanced",
        ),
        (json!({ "saldi": [{ "account": kas, "cents": "" }] }), "required"),
        (
            json!({ "saldi": [{ "account": kas, "cents": "1000" }, { "account": kas, "cents": "-1000" }] }),
            "balansAccount",
        ),
    ] {
        let field = if error == "balansAccount" {
            "saldi.1.account"
        } else {
            "saldi"
        };
        app.post("/beginbalans")
            .acting_as(&pen)
            .with_session(session(a))
            .json(body)
            .await
            .assert_invalid(&[field]);
    }
    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 0);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_result_account_is_refused_by_the_form_and_the_database(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (zaal, kas) = a
        .scope(async || Ok((account("4000").await?.to_string(), account("1000").await?.to_string())))
        .await?;

    app.post("/beginbalans")
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "saldi": [{ "account": zaal, "cents": "1000" }, { "account": kas, "cents": "-1000" }] }))
        .await
        .assert_invalid(&["saldi.0.account"]);

    let refused = a
        .scope(async || JournalEntry::post(&pen, SOURCE, opening("4000", "1000").await?).await)
        .await;
    assert!(db::is_check_violation(&refused.unwrap_err()));
    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 0);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_boekjaar_holds_one_opening_entry(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let body = a.scope(saldi).await?;
    for _ in 0..2 {
        app.post("/beginbalans")
            .acting_as(&pen)
            .with_session(session(a))
            .json(body.clone())
            .await;
    }
    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 1);
        Ok(())
    })
    .await?;
    app.post("/beginbalans")
        .acting_as(&pen)
        .with_session(session(a))
        .json(body)
        .await
        .assert_invalid(&["saldi"]);

    // The unique index refuses a second one past the form.
    let refused = a
        .scope(async || JournalEntry::post(&pen, SOURCE, opening("1000", "0500").await?).await)
        .await
        .unwrap_err();
    assert!(matches!(
        refused.downcast_ref::<PostingError>(),
        Some(PostingError::OpeningExists)
    ));

    Ok(())
}

#[laravel::test]
async fn the_opening_entry_opens_only_the_first_boekjaar_on_its_first_day(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    let late = a
        .scope(async || {
            let lines = vec![
                line(account("1000").await?, Side::Debit, 1_000),
                line(account("0500").await?, Side::Credit, 1_000),
            ];
            let entry = NewEntry::new(date(2026, 9, 2), "Beginbalans".to_owned(), lines)?.opening();
            JournalEntry::post(&pen, SOURCE, entry).await
        })
        .await;
    assert!(db::is_check_violation(&late.unwrap_err()));

    let next = a
        .scope(async || {
            Boekjaar::open_next(&pen, Length::TwelveMonths).await?;
            let lines = vec![
                line(account("1000").await?, Side::Debit, 1_000),
                line(account("0500").await?, Side::Credit, 1_000),
            ];
            let entry = NewEntry::new(date(2027, 9, 1), "Beginbalans".to_owned(), lines)?.opening();
            JournalEntry::post(&pen, SOURCE, entry).await
        })
        .await;
    assert!(db::is_check_violation(&next.unwrap_err()));

    Ok(())
}

#[laravel::test]
async fn the_posted_opening_entry_never_changes(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || JournalEntry::post(&pen, SOURCE, opening("1000", "0500").await?).await)
        .await?;

    for statement in [
        "UPDATE journal_entries SET opening = false",
        "UPDATE journal_lines SET amount = amount * 2",
        "DELETE FROM journal_entries",
    ] {
        let refused = a
            .scope(async || db::transaction(async |tx| tx.query(statement).unprepared().await.map(drop)).await)
            .await;
        let refused = refused.unwrap_err().to_string();
        assert!(refused.contains("never change"), "{statement}: {refused}");
    }

    Ok(())
}

// NOTE: owner decision on #224: only the penningmeester enters the beginbalans; the kascommissie
// and the aspirant-penningmeester read it (BW 2:48 lid 2).
#[laravel::test]
async fn only_the_penningmeester_enters_and_every_role_reads_the_beginbalans(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (kas, aspirant, booker, nobody, body) = a
        .scope(async || {
            let kas = with_role(
                &pen,
                "kas",
                Grant::Kascommissie {
                    appointed_on: date(2026, 10, 1),
                },
            )
            .await?;
            let aspirant = with_role(&pen, "aspirant", Grant::AspirantPenningmeester).await?;
            let booker = with_role(&pen, "booker", Grant::Bestuur).await?;
            Role::set_may_book(&pen, booker.id, true).await?;
            Ok((kas, aspirant, booker, member("nobody").await?, saldi().await?))
        })
        .await?;

    for user in [&kas, &aspirant, &booker, &nobody] {
        app.post("/beginbalans")
            .acting_as(user)
            .with_session(session(a))
            .json(body.clone())
            .await
            .assert_forbidden();
    }
    app.get("/beginbalans")
        .acting_as(&nobody)
        .with_session(session(a))
        .await
        .assert_forbidden();
    for user in [&kas, &aspirant] {
        app.get("/beginbalans")
            .acting_as(user)
            .with_session(session(a))
            .await
            .assert_ok()
            .assert_inertia()
            .equals("canEnter", false)
            .equals("entry", Value::Null)
            .has_count("saldi", 0);
    }
    let refused = a
        .scope(async || JournalEntry::post(&booker, SOURCE, opening("1000", "0500").await?).await)
        .await;
    assert_eq!(refused.unwrap_err().status(), 403);

    app.post("/beginbalans")
        .acting_as(&pen)
        .with_session(session(a))
        .json(body)
        .await
        .assert_redirect_to("/beginbalans");
    for user in [&kas, &aspirant] {
        app.get("/beginbalans")
            .acting_as(user)
            .with_session(session(a))
            .await
            .assert_ok()
            .assert_inertia()
            .equals("canEnter", false)
            .equals("entry.number", "2026-0001")
            .has_count("saldi", 8);
    }

    Ok(())
}

#[laravel::test]
async fn another_vereniging_neither_sees_nor_books_on_the_beginbalans(app: Application) -> laravel::Result<()> {
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let body = a.scope(saldi).await?;
    app.post("/beginbalans")
        .acting_as(&pen_a)
        .with_session(session(a))
        .json(body.clone())
        .await
        .assert_redirect_to("/beginbalans");

    app.get("/beginbalans")
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("entry", Value::Null)
        .equals("canEnter", true);
    // A's accounts are no balans accounts of B.
    app.post("/beginbalans")
        .acting_as(&pen_b)
        .with_session(session(b))
        .json(body)
        .await
        .assert_invalid(&["saldi.0.account"]);
    b.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 0);
        Ok(())
    })
    .await
}

// NOTE: owner decision on #224 and #340: the penningmeester attaches the source document of the
// beginbalans; every role reads it, and a linked document is kept (BW 2:10 lid 3).
#[laravel::test]
async fn the_penningmeester_attaches_the_source_document_and_every_role_reads_it(
    app: Application,
) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let entry = a
        .scope(async || JournalEntry::post(&pen, SOURCE, opening("1000", "0500").await?).await)
        .await?;
    let (kas, aspirant, booker, nobody) = a
        .scope(async || {
            let kas = with_role(
                &pen,
                "kas",
                Grant::Kascommissie {
                    appointed_on: date(2026, 10, 1),
                },
            )
            .await?;
            let aspirant = with_role(&pen, "aspirant", Grant::AspirantPenningmeester).await?;
            let booker = with_role(&pen, "booker", Grant::Bestuur).await?;
            Role::set_may_book(&pen, booker.id, true).await?;
            Ok((kas, aspirant, booker, member("nobody").await?))
        })
        .await?;
    let path = format!("/boekingen/{}/documenten", entry.id);

    app.post(&path)
        .acting_as(&booker)
        .with_session(session(a))
        .attach("files", Attachment::from_data(pdf(), "balans-2025.pdf"))
        .await
        .assert_forbidden();
    app.get("/beginbalans")
        .acting_as(&booker)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("canAddDocument", false);
    app.post(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .attach("files", Attachment::from_data(pdf(), "balans-2025.pdf"))
        .await
        .assert_redirect();
    let document = a.scope(async || Document::query().first_or_fail().await).await?;
    assert_eq!(document.journal_entry_id, Some(entry.id));
    app.get("/beginbalans")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("canAddDocument", true)
        .has_count("documents", 1)
        .equals("documents.0.name", "balans-2025.pdf");

    for reader in [&kas, &aspirant] {
        app.get("/beginbalans")
            .acting_as(reader)
            .with_session(session(a))
            .await
            .assert_inertia()
            .equals("canAddDocument", false)
            .has_count("documents", 1);
        app.get(format!("/boekingen/{}", entry.id))
            .acting_as(reader)
            .with_session(session(a))
            .await
            .assert_inertia()
            .equals("canAddDocument", false)
            .has_count("documents", 1);
        app.get(format!("/documenten/{}/pagina/1", document.id))
            .acting_as(reader)
            .with_session(session(a))
            .await
            .assert_ok();
        app.get(format!("/documenten/{}/bestand", document.id))
            .acting_as(reader)
            .with_session(session(a))
            .await
            .assert_ok();
    }
    app.get(format!("/documenten/{}/bestand", document.id))
        .acting_as(&nobody)
        .with_session(session(a))
        .await
        .assert_forbidden();
    app.get(format!("/documenten/{}/bestand", document.id))
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_not_found();

    let deleted = a
        .scope(async || Document::query().filter(Document::id.eq(document.id)).delete().await)
        .await;
    assert!(deleted.is_err(), "the database keeps the document of the opening entry");

    Ok(())
}

/// The lines of an entry as (account number, signed cents, RGS mutatie code).
async fn coded(entry: &JournalEntry) -> laravel::Result<Vec<(String, i64, Option<String>)>> {
    let mut lines = Vec::new();
    for line in JournalLine::query()
        .filter(JournalLine::journal_entry_id.eq(entry.id))
        .order_by(JournalLine::id)
        .get()
        .await?
    {
        let number = app::models::Account::query()
            .filter(app::models::Account::id.eq(line.account_id))
            .first_or_fail()
            .await?
            .number;
        lines.push((number, line.amount.get(), line.rgs_mutatie));
    }
    Ok(lines)
}

// NOTE: RGS 3.9: Beg is the beginbalans; decision of 2026-12-17 on #346: the reversal and the
// corrected lines of the opening entry keep it, so the correction stays part of the beginsaldo.
#[laravel::test]
async fn a_correction_of_the_beginbalans_keeps_beg_and_the_beginsaldo(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || {
        let original = JournalEntry::post(&pen, SOURCE, opening("1000", "0500").await?).await?;
        let corrected = NewEntry::new(
            date(2026, 10, 5),
            "Beginbalans".to_owned(),
            vec![
                line(account("1000").await?, Side::Debit, 2_500),
                line(account("0500").await?, Side::Credit, 2_500),
            ],
        )?;
        let (reversal, corrected) =
            JournalEntry::correct(&pen, SOURCE, original.id, corrected, "Kas was hoger").await?;
        check_now().await?;
        let beg = Some("BEivOvrAlrBeg".to_owned());
        assert_eq!(
            coded(&reversal).await?,
            [
                ("1000".to_owned(), -1_000, None),
                ("0500".to_owned(), 1_000, beg.clone())
            ]
        );
        assert_eq!(
            coded(&corrected).await?,
            [("1000".to_owned(), 2_500, None), ("0500".to_owned(), -2_500, beg)]
        );

        let boekjaar = Boekjaar::query().first_or_fail().await?;
        let reserve = account("0500").await?;
        let whole = Selection::whole(&boekjaar);
        assert_eq!(report::opening(&boekjaar, reserve, &whole).await?.get(), -2_500);
        assert!(
            report::account_lines(&boekjaar, reserve, &whole, Cents::new(-2_500)?)
                .await?
                .is_empty()
        );
        let shown = Selection {
            hide_corrected: true,
            ..whole
        };
        assert_eq!(report::opening(&boekjaar, reserve, &shown).await?.get(), -2_500);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_correction_of_another_entry_gets_no_beg(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || {
        let lines = vec![
            line(account("1000").await?, Side::Debit, 1_000),
            line(account("0500").await?, Side::Credit, 1_000),
        ];
        let original = JournalEntry::post(
            &pen,
            SOURCE,
            NewEntry::new(date(2026, 10, 1), "Inleg".to_owned(), lines)?,
        )
        .await?;
        let corrected = NewEntry::new(
            date(2026, 10, 5),
            "Inleg".to_owned(),
            vec![
                line(account("1000").await?, Side::Debit, 2_500),
                line(account("0500").await?, Side::Credit, 2_500),
            ],
        )?;
        let (reversal, corrected) = JournalEntry::correct(&pen, SOURCE, original.id, corrected, "Bedrag").await?;
        check_now().await?;
        for entry in [&reversal, &corrected] {
            assert!(coded(entry).await?.iter().all(|(_, _, code)| code.is_none()));
        }
        Ok(())
    })
    .await
}
