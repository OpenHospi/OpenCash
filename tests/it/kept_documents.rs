// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Documents that are still current outlast their boekjaar: an asset on the balance sheet or an
//! "Actueel tot" keeps their entry until its own date (docs/ARCHITECTURE.md 4.11).

use app::models::retention::{KeptMail, KeptMailing, RetentionMail, RetentionMailing};
use app::models::{
    Asset, AuditAction, AuditRecord, Boekjaar, BoekjaarId, Document, DocumentId, Grant, JournalEntry, JournalEntryId,
    User, VerenigingId,
};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::mail;
use laravel::queue;
use laravel::storage;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};
use serde_json::{Value, json};

use super::assets::{algemeen, line_of, make, purchase, result_account};
use super::database::check_now;
use super::documents::{photo, session};
use super::dormancy::sign_in;
use super::retention::{Books, boekjaar_exists, books, post, run_on};
use super::verenigingen::{give_role, member, vereniging};

/// The saldo of every account over every line, carried saldi included: what the books hold.
async fn saldi(a: VerenigingId) -> laravel::Result<Vec<(i64, i64)>> {
    a.scope(async || {
        db::query!(
            "SELECT account_id, sum(amount)::bigint AS saldo FROM ledger_lines
              WHERE vereniging_id = {a} GROUP BY account_id HAVING sum(amount) <> 0 ORDER BY account_id"
        )
        .select_as::<(i64, i64)>()
        .await
    })
    .await
}

/// Runs the schedule on the days of the three notices before `kept_until` and on the day after it.
async fn run_through(app: &Application, kept_until: Date) -> laravel::Result<()> {
    for on in [
        kept_until.checked_sub(3.months())?,
        kept_until.checked_sub(1.month())?,
        kept_until.checked_sub(7.days())?,
        kept_until.checked_add(1.day())?,
    ] {
        run_on(app, on).await?;
    }
    Ok(())
}

async fn receipt_of(a: VerenigingId, entry: JournalEntryId) -> laravel::Result<DocumentId> {
    a.scope(async || {
        Ok(Document::query()
            .filter(Document::journal_entry_id.eq(entry))
            .first_or_fail()
            .await?
            .id)
    })
    .await
}

async fn entry_exists(a: VerenigingId, id: JournalEntryId) -> laravel::Result<bool> {
    a.scope(async || JournalEntry::query().filter(JournalEntry::id.eq(id)).exists().await)
        .await
}

fn current(app: &Application, pen: &User, a: VerenigingId, document: DocumentId, body: Value) -> TestRequest {
    app.put(format!("/documenten/{document}/actueel"))
        .acting_as(pen)
        .with_session(session(a))
        .from("/documenten")
        .json(body)
}

/// The archive row of `document` on the documents page.
async fn row(app: &Application, pen: &User, a: VerenigingId, boekjaar: BoekjaarId, document: DocumentId) -> Value {
    let response = app
        .get(format!("/documenten?boekjaar={boekjaar}"))
        .acting_as(pen)
        .with_session(session(a))
        .await;
    let props = response.assert_ok().assert_inertia().page().props.clone();
    props["archive"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["id"] == json!(document)))
        .cloned()
        .unwrap_or(Value::Null)
}

// NOTE: BW 2:10 lid 3 and AWR art. 52 lid 4; Belastingdienst, "Hoelang moet u gegevens bewaren?":
// the seven years start once a document is no longer current; the latest term wins.
#[laravel::test]
async fn the_page_shows_until_when_a_document_is_kept_and_why(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let Books { first, expense, .. } = books(&app, a, &pen).await?;
    let receipt = receipt_of(a, expense).await?;

    let kept = |body: Value| {
        let (app, pen) = (&app, &pen);
        async move {
            current(app, pen, a, receipt, body)
                .await
                .assert_redirect_back_without_errors();
            row(app, pen, a, first, receipt).await["kept"].clone()
        }
    };
    assert_eq!(
        row(&app, &pen, a, first, receipt).await["kept"],
        json!({ "until": "2034-08-31", "by": "boekjaar" })
    );
    // Current until a day of the second boekjaar: seven years after its end.
    assert_eq!(
        kept(json!({ "until": "2028-03-01", "open": false })).await,
        json!({ "until": "2035-08-31", "by": "actueel" })
    );
    // Current until a day of its own boekjaar: the boekjaar's term stays.
    assert_eq!(
        kept(json!({ "until": "2027-01-01", "open": false })).await,
        json!({ "until": "2034-08-31", "by": "boekjaar" })
    );
    // Still running, or until a day no boekjaar holds yet: no end yet.
    assert_eq!(
        kept(json!({ "until": null, "open": true })).await,
        json!({ "until": null, "by": "actueel" })
    );
    assert_eq!(
        kept(json!({ "until": "2031-01-01", "open": false })).await,
        json!({ "until": null, "by": "actueel" })
    );
    assert_eq!(
        row(&app, &pen, a, first, receipt).await["current"],
        json!({ "until": "2031-01-01", "open": false })
    );
    current(&app, &pen, a, receipt, json!({ "until": "2028-03-01", "open": true }))
        .await
        .assert_invalid_messages(&[("until", "documentCurrentBoth")]);
    a.scope(async || {
        let set = AuditRecord::query()
            .filter(AuditRecord::action.eq(AuditAction::DocumentCurrentSet))
            .count()
            .await?;
        assert_eq!(set, 4);
        Ok(())
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_of_the_vereniging_sets_actueel_tot(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let Books { expense, .. } = books(&app, a, &pen).await?;
    let receipt = receipt_of(a, expense).await?;
    let others = a
        .scope(async || {
            let mut others = Vec::new();
            for (name, grant) in [
                ("bestuur", Some(Grant::Bestuur)),
                (
                    "kas",
                    Some(Grant::Kascommissie {
                        appointed_on: date(2026, 9, 1),
                    }),
                ),
                ("aspirant", Some(Grant::AspirantPenningmeester)),
                ("lid", None),
            ] {
                let user = member(name).await?;
                if let Some(grant) = grant {
                    give_role(&pen, user.id, grant).await?;
                }
                others.push(user);
            }
            Ok(others)
        })
        .await?;
    let body = json!({ "until": null, "open": true });
    for user in &others {
        current(&app, user, a, receipt, body.clone()).await.assert_status(403);
    }
    let (b, other) = vereniging(&app, "B").await?;
    current(&app, &other, b, receipt, body).await.assert_status(404);
    a.scope(async || {
        let document = Document::query()
            .filter(Document::id.eq(receipt))
            .first_or_fail()
            .await?;
        assert!(!document.current_open && document.current_until.is_none());
        assert_eq!(
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::DocumentCurrentSet))
                .count()
                .await?,
            0
        );
        Ok(())
    })
    .await?;

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.11: a document still current stays after its boekjaar, with its
// entry, and goes on its own date after the same three notices.
#[laravel::test]
async fn a_current_document_outlasts_its_boekjaar_and_goes_on_its_own_date(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let Books { first, expense, .. } = books(&app, a, &pen).await?;
    let receipt = receipt_of(a, expense).await?;
    let file = format!("documents/{a}/{receipt}/1");
    current(&app, &pen, a, receipt, json!({ "until": null, "open": true }))
        .await
        .assert_redirect_back_without_errors();
    let before = saldi(a).await?;

    // In its export year the boekjaar is on no page, its documents neither.
    app.travel_to(date(2034, 9, 1).at(12, 0, 0, 0).in_tz("Europe/Amsterdam")?);
    let page = app.get("/documenten").acting_as(&pen).with_session(session(a)).await;
    let props = page.assert_ok().assert_inertia().page().props.clone();
    for list in ["inbox", "archive"] {
        let rows = props[list].as_array().or_abort(500)?;
        assert!(rows.iter().all(|row| row["id"] != json!(receipt)), "{list}");
    }

    run_through(&app, date(2035, 8, 31)).await?;
    assert!(!boekjaar_exists(a, first).await?, "the boekjaar went");
    assert!(
        entry_exists(a, expense).await?,
        "the entry of the current document stayed"
    );
    assert!(disk.exists(&file).await?, "and its file");
    assert_eq!(saldi(a).await?, before, "the lines it kept are counted once");
    let shown = a
        .scope(async || {
            Ok(Boekjaar::query()
                .order_by(Boekjaar::starts_on.desc())
                .first_or_fail()
                .await?
                .id)
        })
        .await?;
    app.travel_to(date(2035, 9, 2).at(12, 0, 0, 0).in_tz("Europe/Amsterdam")?);
    // The penningmeester signs in after the years the test skips, or the vereniging sleeps.
    sign_in(&app, &pen).await?;
    let kept = row(&app, &pen, a, shown, receipt).await;
    assert_eq!(kept["entry"], json!({ "id": null, "number": "2026-0003" }));
    assert_eq!(kept["kept"], json!({ "until": null, "by": "actueel" }));

    // Current until a day of the second boekjaar: kept until 2035-08-31, then the export year.
    current(&app, &pen, a, receipt, json!({ "until": "2028-03-01", "open": false }))
        .await
        .assert_redirect_back_without_errors();
    let queue = queue::fake();
    run_on(&app, date(2036, 5, 31)).await?;
    let pushed = queue.pushed::<KeptMailing>();
    assert_eq!(pushed.len(), 1);
    let job = pushed[0].job();
    assert_eq!(
        (job.entries.as_slice(), job.kept_until),
        ([expense].as_slice(), date(2036, 8, 31))
    );
    let mail = mail::fake();
    app.job(KeptMailing {
        vereniging: a,
        entries: vec![expense],
        kept_until: date(2036, 8, 31),
    })
    .await
    .assert_succeeded();
    mail.assert_sent_where::<KeptMail>(|notice| {
        notice.has_to("pen@example.test")
            && notice
                .text()
                .is_some_and(|text| text.contains(&format!("2026-0003 (D{receipt})")) && text.contains("2036-09-01"))
    });
    run_on(&app, date(2036, 7, 31)).await?;
    run_on(&app, date(2036, 8, 24)).await?;
    assert_eq!(queue.pushed::<KeptMailing>().len(), 3, "three notices");
    run_on(&app, date(2036, 8, 31)).await?;
    assert!(entry_exists(a, expense).await?, "kept through its last day");
    run_on(&app, date(2036, 9, 1)).await?;
    assert!(!entry_exists(a, expense).await?, "gone the day after");
    assert!(!disk.exists(&file).await?, "with its file");
    assert_eq!(saldi(a).await?, before, "its lines joined the carried saldi");
    a.scope(async || {
        let deleted = AuditRecord::query()
            .filter(AuditRecord::action.eq(AuditAction::KeptEntryDeleted))
            .get()
            .await?;
        assert_eq!(deleted.len(), 1);
        assert_eq!(deleted[0].subject_id, i64::from(expense));
        assert!(
            Document::query()
                .filter(Document::id.eq(receipt))
                .first()
                .await?
                .is_none()
        );
        Ok(())
    })
    .await?;

    Ok(())
}

// NOTE: Belastingdienst, "Hoelang moet u gegevens bewaren?": the documents of an asset stay while
// it is on the balance sheet; its boekjaren go all the same, and the asset's own entries stay.
#[laravel::test]
async fn a_boekjaar_holding_an_asset_and_its_depreciation_erases(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let Books { first, third, .. } = books(&app, a, &pen).await?;
    let (bought, body, second) = a
        .scope(async || {
            let bought = purchase(&pen, date(2026, 10, 5), 120_000).await?;
            let line = line_of(&bought, "0100").await?;
            result_account(&pen).await?;
            let second = Boekjaar::query()
                .order_by(Boekjaar::starts_on)
                .get()
                .await?
                .get(1)
                .map(|boekjaar| boekjaar.id)
                .or_abort(500)?;
            Ok((bought, make(line, &algemeen().await?), second))
        })
        .await?;
    let post_json = |path: &str, body: Value| {
        app.post(path)
            .acting_as(&pen)
            .with_session(session(a))
            .from("/vaste-activa")
            .json(body)
    };
    post_json("/vaste-activa", body)
        .await
        .assert_redirect_back_without_errors();
    for boekjaar in [first, second] {
        post_json("/vaste-activa/afschrijving", json!({ "boekjaar": boekjaar }))
            .await
            .assert_redirect_back_without_errors();
    }
    let asset = a.scope(async || Ok(Asset::query().first_or_fail().await?.id)).await?;
    post_json(
        &format!("/vaste-activa/{asset}/afvoering"),
        json!({ "date": "2028-12-01", "proceeds": 0 }),
    )
    .await
    .assert_redirect_back_without_errors();
    let depreciations = a
        .scope(async || {
            check_now().await?;
            db::query!("SELECT journal_entry_id FROM asset_depreciations ORDER BY journal_entry_id")
                .select_as::<JournalEntryId>()
                .await
        })
        .await?;
    assert_eq!(depreciations.len(), 3, "two years and the part year of the disposal");
    let before = saldi(a).await?;

    // The asset left the balance sheet in the third boekjaar: its documents stay to 2036-08-31.
    run_through(&app, date(2035, 8, 31)).await?;
    assert!(!boekjaar_exists(a, first).await?, "the boekjaar of the purchase went");
    assert!(entry_exists(a, bought.id).await?, "the purchase stayed");
    assert!(entry_exists(a, depreciations[0]).await?, "and the year's depreciation");
    assert_eq!(saldi(a).await?, before);
    run_through(&app, date(2036, 8, 31)).await?;
    assert!(!boekjaar_exists(a, second).await?);
    assert!(entry_exists(a, depreciations[1]).await?);
    assert_eq!(saldi(a).await?, before);

    // The kept entries and the third boekjaar end on the same day; the asset goes with them.
    run_through(&app, date(2037, 8, 31)).await?;
    assert!(!entry_exists(a, bought.id).await?);
    assert!(!boekjaar_exists(a, third).await?, "the boekjaar of the disposal went");
    a.scope(async || {
        assert_eq!(Asset::query().count().await?, 0);
        Ok(())
    })
    .await?;
    assert_eq!(saldi(a).await?, before, "every line is carried once");

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.11 (owner, 2026-12-18): no matching of open items; the first notice
// asks the penningmeester about documents on a debiteuren or crediteuren account not at zero.
#[laravel::test]
async fn the_first_notice_lists_documents_that_may_belong_to_an_open_claim(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let Books { first, .. } = books(&app, a, &pen).await?;
    let unpaid = a
        .scope(async || {
            let unpaid = post(&pen, date(2026, 11, 2), "4010", "1400", 2_500).await?.id;
            check_now().await?;
            Ok(unpaid)
        })
        .await?;
    app.post(format!("/boekingen/{unpaid}/documenten"))
        .acting_as(&pen)
        .with_session(session(a))
        .attach("files", Attachment::from_data(photo(), "factuur.png"))
        .await
        .assert_redirect();
    let invoice = receipt_of(a, unpaid).await?;

    let mail = mail::fake();
    app.job(RetentionMailing {
        vereniging: a,
        boekjaar: first,
        first: true,
        xaf_file: None,
    })
    .await
    .assert_succeeded();
    let listed = format!("2026-0004 (D{invoice})");
    mail.assert_sent_where::<RetentionMail>(|notice| notice.text().is_some_and(|text| text.contains(&listed)));

    // A later notice, or a document marked current, lists nothing.
    current(&app, &pen, a, invoice, json!({ "until": "2027-06-30", "open": false }))
        .await
        .assert_redirect_back_without_errors();
    let mail = mail::fake();
    app.job(RetentionMailing {
        vereniging: a,
        boekjaar: first,
        first: true,
        xaf_file: None,
    })
    .await
    .assert_succeeded();
    assert!(
        mail.sent::<RetentionMail>()
            .iter()
            .all(|notice| notice.text().is_some_and(|text| !text.contains(&listed)))
    );

    Ok(())
}

#[laravel::test]
async fn the_app_neither_keeps_nor_erases_an_entry_itself(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let Books { first, expense, .. } = books(&app, a, &pen).await?;
    a.scope(async || {
        for sql in [
            format!("INSERT INTO kept_entries (journal_entry_id, boekjaar_id, kept_on) VALUES ({expense}, {first}, '2035-09-01')"),
            format!("SELECT erase_entries({a}, ARRAY[{expense}]::bigint[], '{{}}', '2035-09-01')"),
        ] {
            let refused =
                db::transaction(async |tx| tx.query(db::AssertSqlSafe(sql.as_str())).unprepared().await.map(drop)).await;
            assert!(
                refused.as_ref().is_err_and(|error| error.to_string().contains("permission denied")),
                "{sql}: {refused:?}"
            );
        }
        // Nothing kept: the call deletes nothing.
        let erased = db::query!("SELECT outcome FROM erase_kept_entries(ARRAY[{expense}]::bigint[], '2035-09-01')")
            .scalar::<String>()
            .await?;
        assert_eq!(erased.as_deref(), Some("erased"));
        assert!(JournalEntry::query().filter(JournalEntry::id.eq(expense)).exists().await?);
        Ok(())
    })
    .await?;

    Ok(())
}
