// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The retention schedule: each boekjaar stays 7 years after its end and one more, on every page
//! until it goes, after one notice three months before (docs/ARCHITECTURE.md 4.11).

use app::config::database::ADMIN_CONNECTION;
use app::mail::{RetentionMail, RetentionMailing};
use app::models::retention;
use app::models::{
    Account, AccountId, AuditAction, AuditRecord, Boekjaar, BoekjaarId, Document, JournalEntry, JournalEntryId, Length,
    NewEntry, NewLine, User, VerenigingId,
};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::mail;
use laravel::queue;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};
use opencash_money::{Amount, Side, Signed};
use serde_json::Value;

use super::database::{check_now, unique_id, with_own_database};
use super::documents::{photo, session};
use super::verenigingen::vereniging;

const SOURCE: &str = "retention-test";

async fn account(number: &str) -> laravel::Result<AccountId> {
    Ok(Account::query()
        .filter(Account::number.eq(number))
        .first_or_fail()
        .await?
        .id)
}

/// Posts `cents` from `credit` to `debit` on `on`.
pub(crate) async fn post(pen: &User, on: Date, debit: &str, credit: &str, cents: i64) -> laravel::Result<JournalEntry> {
    let line = async |number: &str, side: Side| -> laravel::Result<NewLine> {
        Ok(NewLine {
            account: account(number).await?,
            booking: Signed::new(side, Amount::new(cents).expect("a positive amount")),
            kostenplaats: None,
            subkostenplaats: None,
            btw_code: None,
            rgs_mutatie: None,
            relatie: None,
        })
    };
    let lines = vec![line(debit, Side::Debit).await?, line(credit, Side::Credit).await?];
    JournalEntry::post(
        pen,
        SOURCE,
        NewEntry::new(on, "Synthetische boeking".to_owned(), lines)?,
    )
    .await
}

/// The books of the tests: three boekjaren from 2026-09-01, with entries in each, and the
/// receipt of the first year's expense in the storage.
pub(crate) struct Books {
    pub(crate) first: BoekjaarId,
    pub(crate) third: BoekjaarId,
    pub(crate) expense: JournalEntryId,
}

pub(crate) async fn books(app: &Application, a: VerenigingId, pen: &User) -> laravel::Result<Books> {
    let (first, third, expense) = a
        .scope(async || {
            let first = Boekjaar::query().first_or_fail().await?.id;
            Boekjaar::open_next(pen, Length::TwelveMonths).await?;
            let third = Boekjaar::open_next(pen, Length::TwelveMonths).await?.id;
            post(pen, date(2026, 9, 5), "1100", "0500", 100_000).await?;
            post(pen, date(2026, 10, 1), "1100", "8000", 50_000).await?;
            let expense = post(pen, date(2026, 10, 10), "4010", "1100", 12_000).await?.id;
            post(pen, date(2027, 10, 1), "1100", "8000", 40_000).await?;
            post(pen, date(2028, 10, 1), "1100", "8000", 30_000).await?;
            post(pen, date(2028, 11, 1), "4010", "1100", 5_000).await?;
            check_now().await?;
            Ok((first, third, expense))
        })
        .await?;
    app.post(format!("/boekingen/{expense}/documenten"))
        .acting_as(pen)
        .with_session(session(a))
        .attach("files", Attachment::from_data(photo(), "bon.png"))
        .await
        .assert_redirect();

    Ok(Books { first, third, expense })
}

fn reports(books: &Books, bank: AccountId) -> Vec<String> {
    let year = books.third;
    vec![
        format!("/rapporten/grootboek?boekjaar={year}"),
        format!("/rapporten/grootboek/{bank}?boekjaar={year}"),
        format!("/rapporten/saldibalans?boekjaar={year}"),
        format!("/rapporten/balans?boekjaar={year}"),
        format!("/rapporten/staat-van-baten-en-lasten?boekjaar={year}"),
        format!("/rapporten/kostenplaatsen?boekjaar={year}"),
    ]
}

/// The props of every report of the third boekjaar, as the penningmeester reads them.
async fn figures(app: &Application, a: VerenigingId, pen: &User, pages: &[String]) -> Vec<Value> {
    let mut figures = Vec::with_capacity(pages.len());
    for page in pages {
        let response = app.get(page).acting_as(pen).with_session(session(a)).await;
        let mut props = response.assert_ok().assert_inertia().page().props.clone();
        // The flash, the errors, the user's own data and the response's nonce are no figures.
        for shared in ["auth", "flash", "errors", "vereniging", "locale", "cspNonce"] {
            props.remove(shared);
        }
        // The top bar lists the boekjaren, so the deleted one leaves that list.
        if let Some(Value::Object(boekjaar)) = props.get_mut("shell").and_then(|shell| shell.get_mut("boekjaar")) {
            boekjaar.remove("list");
        }
        figures.push(Value::Object(props));
    }
    figures
}

/// Tells whether `id` still holds its books: not deleted by the retention schedule.
pub(crate) async fn boekjaar_exists(a: VerenigingId, id: BoekjaarId) -> laravel::Result<bool> {
    a.scope(async || {
        Boekjaar::query()
            .filter(Boekjaar::vereniging_id.eq(a))
            .filter(Boekjaar::id.eq(id))
            .filter(Boekjaar::erased_on.is_null())
            .exists()
            .await
    })
    .await
}

/// Runs the daily schedule on `on`, just after midnight in the Netherlands.
pub(crate) async fn run_on(app: &Application, on: Date) -> laravel::Result<()> {
    app.travel_to(on.at(0, 5, 0, 0).in_tz("Europe/Amsterdam")?);
    retention::run().await
}

// NOTE: BW 2:10 lid 3 and AWR art. 52 lid 4 (7 years); docs/ARCHITECTURE.md 4.11 (#759 decision 6):
// one more year, on every page until it goes, and one notice 3 months before, "op of na <datum>".
#[laravel::test]
async fn a_boekjaar_goes_after_its_notices_and_the_next_years_figures_stay(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&app, a, &pen).await?;
    let receipt = a
        .scope(async || {
            Document::query()
                .filter(Document::journal_entry_id.eq(books.expense))
                .first_or_fail()
                .await
        })
        .await?
        .id;
    let file = format!("documents/{a}/{receipt}");
    disk.assert_exists(&format!("{file}/original")).await;
    let bank = a.scope(async || account("1100").await).await?;
    let pages = reports(&books, bank);

    // The first boekjaar ends 2027-08-31 and is kept until 2035-08-31, on every page.
    app.travel_to(date(2035, 8, 31).at(12, 0, 0, 0).in_tz("Europe/Amsterdam")?);
    app.get(format!("/boekingen/{}", books.expense))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok();
    app.get(format!("/exports/{}", books.first))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok();

    let before = figures(&app, a, &pen, &pages).await;

    let queue = queue::fake();
    run_on(&app, date(2035, 5, 30)).await?;
    assert!(
        queue.pushed::<RetentionMailing>().is_empty(),
        "no notice before 3 months"
    );
    for on in [
        date(2035, 5, 31),
        date(2035, 6, 1),
        date(2035, 7, 31),
        date(2035, 8, 24),
        date(2035, 8, 31),
    ] {
        run_on(&app, on).await?;
        assert_eq!(queue.pushed::<RetentionMailing>().len(), 1, "one notice by {on}");
        assert!(boekjaar_exists(a, books.first).await?, "kept on {on}");
    }
    let pushed = queue.pushed::<RetentionMailing>();
    let job = pushed[0].job();
    assert_eq!(
        (job.vereniging, job.boekjaar, job.deleted_from),
        (a, books.first, date(2035, 9, 1))
    );

    let mail = mail::fake();
    app.job(RetentionMailing { ..*job }).await.assert_succeeded();
    mail.assert_sent_where::<RetentionMail>(|notice| {
        notice
            .subject()
            .ends_with(" wordt op of na 2035-09-01 uit OpenCash verwijderd")
            && notice.has_to("pen@example.test")
            && notice.text().is_some_and(|text| {
                text.contains("2026-09-01") && text.contains("2027-08-31") && text.contains("2035-09-01")
            })
    });

    run_on(&app, date(2035, 9, 1)).await?;
    assert!(!boekjaar_exists(a, books.first).await?, "deleted the day after");
    assert!(
        !disk.exists(&format!("{file}/original")).await?,
        "the receipt left the storage"
    );
    assert!(boekjaar_exists(a, books.third).await?);
    let late = a
        .scope(async || post(&pen, date(2026, 11, 1), "4010", "1100", 1_000).await)
        .await;
    assert!(
        late.as_ref().is_err_and(db::is_check_violation),
        "a deleted boekjaar takes no entry: {late:?}"
    );
    a.scope(async || {
        let deleted = AuditRecord::query()
            .filter(AuditRecord::action.eq(AuditAction::BoekjaarDeleted))
            .get()
            .await?;
        assert_eq!(deleted.len(), 1);
        assert_eq!(deleted[0].subject_id, i64::from(books.first));
        assert!(
            Document::query()
                .filter(Document::id.eq(receipt))
                .first()
                .await?
                .is_none(),
            "the receipt's row went with its boekjaar"
        );
        Ok(())
    })
    .await?;

    let after = figures(&app, a, &pen, &pages).await;
    assert_eq!(before, after, "every report of a later boekjaar is the same");

    app.command_args(["audit:verify", &a.to_string()])
        .await
        .assert_successful();

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.11: a later entry that answers one of the boekjaar postpones it.
#[laravel::test]
async fn a_later_entry_that_refers_to_the_boekjaar_postpones_it(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let _queue = queue::fake();
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&app, a, &pen).await?;
    a.scope(async || {
        JournalEntry::reverse(
            &pen,
            SOURCE,
            books.expense,
            date(2028, 12, 1),
            "Terugboeking".to_owned(),
        )
        .await?;
        check_now().await
    })
    .await?;
    for on in [date(2035, 5, 31), date(2035, 8, 24), date(2035, 9, 1)] {
        run_on(&app, on).await?;
    }
    assert!(
        boekjaar_exists(a, books.first).await?,
        "kept while a later entry refers to it"
    );
    a.scope(async || {
        assert_eq!(
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::BoekjaarDeleted))
                .count()
                .await?,
            0
        );
        Ok(())
    })
    .await
}

pub(crate) async fn hold(vereniging: VerenigingId, action: &str) -> laravel::Result<()> {
    db::using_connection(ADMIN_CONNECTION, async {
        db::query!(
            "INSERT INTO admin_audit_records (actor, role, action, vereniging_id)
             VALUES ('synthetic-sub', 'bestuur', {action}, {vereniging})"
        )
        .statement()
        .await
    })
    .await
    .map(drop)
}

// NOTE: docs/ARCHITECTURE.md 4.14: nothing of a vereniging goes while a preservation order for
// it runs; the order holds no other vereniging. The hold is an admin record, so it commits.
#[laravel::test]
async fn nothing_goes_while_a_hold_runs_and_the_hold_keeps_no_other(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "retention_holds", 4, &[], async |own| {
        storage::fake("local")?;
        let queue = queue::fake();
        let start = unique_id();
        db::query!("SELECT setval('verenigingen_id_seq', {start})")
            .statement()
            .await?;
        let (a, pen) = vereniging(own, "A").await?;
        let (b, _) = vereniging(own, "B").await?;
        let books = books(own, a, &pen).await?;
        let other = b.scope(async || Boekjaar::query().first_or_fail().await).await?.id;
        hold(a, "hold_started").await?;
        for on in [date(2035, 5, 31), date(2035, 8, 24), date(2035, 9, 1), date(2036, 1, 1)] {
            run_on(own, on).await?;
        }
        assert!(boekjaar_exists(a, books.first).await?, "kept under the hold");
        assert!(!boekjaar_exists(b, other).await?, "the hold keeps no other vereniging");
        let notices: Vec<_> = queue
            .pushed::<RetentionMailing>()
            .iter()
            .map(|pushed| (pushed.job().vereniging, pushed.job().boekjaar))
            .filter(|(vereniging, _)| [a, b].contains(vereniging))
            .collect();
        assert!(
            notices
                .iter()
                .all(|notice| [(a, books.first), (b, other)].contains(notice)),
            "each vereniging hears of its own boekjaar: {notices:?}"
        );

        hold(a, "hold_lifted").await?;
        run_on(own, date(2036, 1, 2)).await?;
        assert!(!boekjaar_exists(a, books.first).await?, "gone once the hold is lifted");

        Ok(())
    })
    .await
}
