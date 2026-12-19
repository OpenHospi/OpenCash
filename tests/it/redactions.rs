// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Taking a personal-data item out of a posted entry or its document while the booking stays
//! (verwerkersovereenkomst art. 7; AVG art. 5 lid 1 onder c and art. 17).

use app::models::{
    Account, AuditAction, AuditRecord, Declaratie, Document, JournalEntry, JournalLine, NewEntry, NewLine, REDACTED,
    RedactedPart, Redaction, User, VerenigingId,
};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::queue;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use opencash_money::{Amount, Side, Signed};
use serde_json::{Value, json};

use super::database::check_now;
use super::declaraties::{DECLARATIES, last, post, submit};
use super::documents::{long_pdf, pdf, photo, session};
use super::roles::Cast;

async fn line(number: &str, side: Side, cents: i64) -> laravel::Result<NewLine> {
    Ok(NewLine {
        account: Account::query()
            .filter(Account::number.eq(number))
            .first_or_fail()
            .await?
            .id,
        booking: Signed::new(side, Amount::new(cents).expect("a positive amount")),
        kostenplaats: None,
        subkostenplaats: None,
        btw_code: None,
        rgs_mutatie: None,
    })
}

/// Posts a borrel paid in cash whose description names a synthetic member.
async fn entry(cast: &Cast) -> laravel::Result<JournalEntry> {
    let pen = &cast.pen;
    cast.id
        .scope(async || {
            let lines = vec![
                line("4010", Side::Debit, 12_000).await?,
                line("1000", Side::Credit, 12_000).await?,
            ];
            let entry = NewEntry::new(
                date(2026, 10, 10),
                "Borrel, voorgeschoten door Synthetisch Lid".to_owned(),
                lines,
            )?;
            JournalEntry::post(pen, "redactions-test", entry).await
        })
        .await
}

async fn redact(app: &Application, a: VerenigingId, user: &User, entry: &JournalEntry, body: Value) -> TestResponse {
    let page = format!("/boekingen/{}", entry.id);
    app.post(format!("{page}/verwijderingen"))
        .acting_as(user)
        .with_session(session(a))
        .from(&page)
        .json(body)
        .await
}

async fn reload(a: VerenigingId, entry: &JournalEntry) -> laravel::Result<(JournalEntry, Vec<JournalLine>)> {
    a.scope(async || {
        let reloaded = JournalEntry::query()
            .filter(JournalEntry::id.eq(entry.id))
            .first_or_fail()
            .await?;
        let lines = JournalLine::query()
            .filter(JournalLine::journal_entry_id.eq(entry.id))
            .order_by(JournalLine::id)
            .get()
            .await?;
        Ok((reloaded, lines))
    })
    .await
}

/// The parts of the lines that make the booking: account, kostenplaats and amount.
fn booking(lines: &[JournalLine]) -> Vec<(String, Option<String>, i64)> {
    lines
        .iter()
        .map(|line| {
            (
                line.account_id.to_string(),
                line.kostenplaats_id.map(|id| id.to_string()),
                line.amount,
            )
        })
        .collect()
}

async fn attach(app: &Application, cast: &Cast, entry: &JournalEntry, file: Vec<u8>, name: &str) -> Document {
    app.post(format!("/boekingen/{}/documenten", entry.id))
        .acting_as(&cast.pen)
        .with_session(session(cast.id))
        .attach("files", Attachment::from_data(file, name))
        .await
        .assert_redirect();
    cast.id
        .scope(async || {
            Document::query()
                .filter(Document::journal_entry_id.eq(entry.id))
                .order_by(Document::id.desc())
                .first_or_fail()
                .await
        })
        .await
        .expect("the document is linked")
}

/// Runs `sql` as the app's user in a transaction of its own and returns the database's refusal.
async fn refusal(a: VerenigingId, sql: &str) -> Option<String> {
    a.scope(async || db::transaction(async |tx| tx.query(db::AssertSqlSafe(sql)).unprepared().await.map(drop)).await)
        .await
        .err()
        .map(|error| error.to_string())
}

// NOTE: AVG art. 17 lid 1 and BW 2:10 lid 3: the description goes, the booking stays as posted,
// and the audit chain records the redaction by id without what it removed.
#[laravel::test]
async fn the_penningmeester_takes_out_a_description_and_the_booking_stays(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let posted = entry(&cast).await?;
    let (before, lines_before) = reload(a, &posted).await?;

    redact(
        &app,
        a,
        &cast.pen,
        &posted,
        json!({ "part": "description", "ground": "niet_nodig" }),
    )
    .await
    .assert_redirect();
    a.scope(async || check_now().await).await?;

    let (after, lines_after) = reload(a, &posted).await?;
    assert_eq!(a.scope(async || after.decrypt_description().await).await?, REDACTED);
    assert_eq!(
        (
            after.number,
            after.booked_on,
            after.boekjaar_id,
            after.posted_by,
            after.line_count
        ),
        (
            before.number,
            before.booked_on,
            before.boekjaar_id,
            before.posted_by,
            before.line_count
        )
    );
    assert_eq!(
        booking(&lines_after),
        booking(&lines_before),
        "accounts and amounts stay"
    );
    assert_eq!(
        lines_after.iter().map(|line| line.amount).sum::<i64>(),
        0,
        "the entry still balances"
    );
    let (redaction, records) = a
        .scope(async || {
            let redaction = Redaction::query().first_or_fail().await?;
            let records = AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::PersonalDataRedacted))
                .get()
                .await?;
            Ok((redaction, records))
        })
        .await?;
    assert_eq!(redaction.part, RedactedPart::Description);
    assert_eq!(redaction.redacted_by, cast.pen.id);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].subject_id, i64::from(redaction.id));
    app.command_args(["audit:verify", &a.to_string()])
        .await
        .assert_successful();

    // The entry page shows the redaction and offers the item no more.
    app.get(format!("/boekingen/{}", posted.id))
        .acting_as(&cast.pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("canRedact", true)
        .equals(
            "redacted",
            json!([{ "part": "description", "document": null, "page": null }]),
        );

    // The same item twice is refused.
    redact(
        &app,
        a,
        &cast.pen,
        &posted,
        json!({ "part": "description", "ground": "wet" }),
    )
    .await
    .assert_invalid(&["part"]);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5: only the penningmeester changes the books; a user of another
// vereniging reaches nothing.
#[laravel::test]
async fn only_the_penningmeester_of_the_vereniging_redacts(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let other = Cast::new(&app, "B").await?;
    let a = cast.id;
    let posted = entry(&cast).await?;
    let body = json!({ "part": "description", "ground": "niet_nodig" });

    for refused in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        redact(&app, a, refused, &posted, body.clone()).await.assert_forbidden();
    }
    redact(&app, other.id, &other.pen, &posted, body)
        .await
        .assert_not_found();
    let (after, _) = reload(a, &posted).await?;
    assert_ne!(a.scope(async || after.decrypt_description().await).await?, REDACTED);
    let count = a.scope(async || Redaction::query().count().await).await?;
    assert_eq!(count, 0);
    app.get(format!("/boekingen/{}", posted.id))
        .acting_as(&cast.bestuurslid)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("canRedact", false);

    Ok(())
}

// NOTE: reliability.md, posted entries are immutable: the database lets the text change only with
// a redaction of the same transaction, and never a date, an amount or an account.
#[laravel::test]
async fn the_database_refuses_any_other_change_to_a_posted_entry(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let posted = entry(&cast).await?;
    let (id, user) = (posted.id, cast.pen.id);

    let without = refusal(
        a,
        &format!("UPDATE journal_entries SET description = description || '\\x00'::bytea WHERE id = {id}"),
    )
    .await;
    assert!(without.is_some(), "no text changes without a redaction");
    let moved = refusal(
        a,
        &format!(
            "INSERT INTO redactions (journal_entry_id, part, ground, redacted_by)
                 VALUES ({id}, 'description', 'niet_nodig', {user});
             UPDATE journal_entries SET booked_on = booked_on + 1, description = description || '\\x00'::bytea WHERE id = {id}"
        ),
    )
    .await;
    assert!(moved.is_some(), "a redaction never moves the date");
    let doubled = refusal(
        a,
        &format!("UPDATE journal_lines SET amount = amount * 2 WHERE journal_entry_id = {id}"),
    )
    .await;
    assert!(doubled.is_some(), "the lines never change");
    let removed = refusal(
        a,
        &format!(
            "INSERT INTO redactions (journal_entry_id, part, ground, redacted_by)
                 VALUES ({id}, 'reason', 'niet_nodig', {user});
             DELETE FROM redactions"
        ),
    )
    .await;
    assert!(removed.is_some(), "a redaction is kept");
    let allowed = refusal(
        a,
        &format!(
            "INSERT INTO redactions (journal_entry_id, part, ground, redacted_by)
                 VALUES ({id}, 'description', 'niet_nodig', {user});
             UPDATE journal_entries SET description = description || '\\x00'::bytea WHERE id = {id}"
        ),
    )
    .await;
    assert_eq!(allowed, None, "the text changes with its redaction");

    Ok(())
}

// NOTE: verwerkersovereenkomst art. 7 lid 1: something on a receipt the bookkeeping does not need
// goes; the page stays as a blank page of its size, in the preview and in the PDF as it came.
#[laravel::test]
async fn a_page_of_a_pdf_and_a_photo_becomes_blank(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let posted = entry(&cast).await?;
    let pdf_document = attach(&app, &cast, &posted, pdf(), "bon.pdf").await;
    let photo_document = attach(&app, &cast, &posted, photo(), "bon.png").await;

    for document in [&pdf_document, &photo_document] {
        let shown = a.scope(async || document.page(1).await).await?;
        redact(
            &app,
            a,
            &cast.pen,
            &posted,
            json!({ "part": "page", "document": document.id, "page": 1, "ground": "rechter" }),
        )
        .await
        .assert_redirect();
        let blank = a.scope(async || document.page(1).await).await?;
        let (before, after) = (
            image::load_from_memory(&shown).expect("a page").to_rgb8(),
            image::load_from_memory(&blank).expect("a page").to_rgb8(),
        );
        assert_eq!(before.dimensions(), after.dimensions(), "the page keeps its size");
        assert!(
            after.pixels().all(|pixel| pixel.0.iter().all(|&value| value > 240)),
            "the page is blank"
        );
    }
    let (original, media_type) = a.scope(async || pdf_document.original().await).await?;
    assert_eq!(media_type, "application/pdf");
    let text = String::from_utf8_lossy(&original);
    assert!(
        !text.contains("Bon synthetisch"),
        "the text of the page is gone from the PDF"
    );
    assert!(text.contains("/MediaBox"), "the page stays");

    // The entry and its other items stay.
    let (after, _) = reload(a, &posted).await?;
    assert_ne!(a.scope(async || after.decrypt_description().await).await?, REDACTED);
    redact(
        &app,
        a,
        &cast.pen,
        &posted,
        json!({ "part": "page", "document": pdf_document.id, "page": 2, "ground": "rechter" }),
    )
    .await
    .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_file_name_and_the_reason_are_taken_out(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let posted = entry(&cast).await?;
    let document = attach(&app, &cast, &posted, pdf(), "Bon Synthetisch Lid.pdf").await;

    redact(
        &app,
        a,
        &cast.pen,
        &posted,
        json!({ "part": "name", "document": document.id, "ground": "autoriteit_persoonsgegevens" }),
    )
    .await
    .assert_redirect();
    let renamed = a
        .scope(async || {
            Document::query()
                .filter(Document::id.eq(document.id))
                .first_or_fail()
                .await
        })
        .await?;
    assert_eq!(a.scope(async || renamed.decrypt_name().await).await?, REDACTED);
    assert_eq!(renamed.journal_entry_id, Some(posted.id), "the document stays linked");

    // An entry without a reason has none to take out, and a document needs its id.
    redact(
        &app,
        a,
        &cast.pen,
        &posted,
        json!({ "part": "reason", "ground": "wet" }),
    )
    .await
    .assert_invalid(&["part"]);
    redact(&app, a, &cast.pen, &posted, json!({ "part": "name", "ground": "wet" }))
        .await
        .assert_invalid(&["document"]);

    Ok(())
}

// NOTE: verwerkersovereenkomst art. 7: the declaratie that made the entry holds the same text, so it
// goes with the entry's description; everything else the member handed in stays.
#[laravel::test]
async fn the_description_goes_from_the_declaratie_that_made_the_entry(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    submit(&app, a, &cast.lid, 3495, 7).await.assert_redirect();
    let declaratie = last(a).await?;
    let cost = a
        .scope(async || {
            Ok(Account::query()
                .filter(Account::number.eq("4010"))
                .first_or_fail()
                .await?
                .id)
        })
        .await?;
    post(
        &app,
        a,
        &cast.pen,
        &format!("{DECLARATIES}/{}/goedkeuring", declaratie.id),
        json!({ "account": cost, "kind": "eigen_kosten" }),
    )
    .await
    .assert_redirect();
    let approved = last(a).await?;
    let posted = a
        .scope(async || JournalEntry::find_or_fail(approved.journal_entry_id.expect("an entry")).await)
        .await?;

    // Outside a redaction, the description of a decided declaratie never changes.
    let sql = format!(
        "UPDATE declaraties SET description = description || '\\x00'::bytea WHERE id = {}",
        approved.id
    );
    let refused = refusal(a, &sql).await.unwrap_or_default();
    assert!(
        refused.contains("decided once"),
        "a decided declaratie keeps its text: {refused}"
    );
    redact(
        &app,
        a,
        &cast.pen,
        &posted,
        json!({ "part": "description", "ground": "niet_nodig" }),
    )
    .await
    .assert_redirect();
    a.scope(async || check_now().await).await?;

    let after: Declaratie = last(a).await?;
    assert_eq!(a.scope(async || after.decrypt_description().await).await?, REDACTED);
    assert_eq!(
        (
            after.cents,
            after.spent_on,
            after.status,
            after.document_id,
            after.iban_index
        ),
        (
            approved.cents,
            approved.spent_on,
            approved.status,
            approved.document_id,
            approved.iban_index
        )
    );

    Ok(())
}

// NOTE: verwerkersovereenkomst art. 7 lid 2: a PDF keeps every page as it came, also past the 20 it
// shows, so a page past them is emptied in the PDF; it has no preview to blank.
#[laravel::test]
async fn a_page_past_the_previews_is_emptied_in_the_pdf(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let posted = entry(&cast).await?;
    let document = attach(&app, &cast, &posted, long_pdf(22), "afschrift.pdf").await;
    assert_eq!((document.pages, document.file_pages), (20, 22));

    redact(
        &app,
        a,
        &cast.pen,
        &posted,
        json!({ "part": "page", "document": document.id, "page": 22, "ground": "wet" }),
    )
    .await
    .assert_redirect();

    let (original, _) = a.scope(async || document.original().await).await?;
    let text = String::from_utf8_lossy(&original);
    assert!(!text.contains("Pagina 22 synthetisch"), "the page is empty");
    assert!(text.contains("Pagina 21 synthetisch"), "the other pages stay");
    assert!(text.contains("/Count 22"), "every page stays");
    redact(
        &app,
        a,
        &cast.pen,
        &posted,
        json!({ "part": "page", "document": document.id, "page": 23, "ground": "wet" }),
    )
    .await
    .assert_not_found();

    Ok(())
}
