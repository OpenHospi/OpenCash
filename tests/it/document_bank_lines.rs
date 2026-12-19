// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::models::{
    AuditAction, AuditRecord, BankLine, Document, DocumentId, Grant, JournalEntry, Role, User, VerenigingId,
};
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::bank_import::{LINES, Line, by_iban, camt, iban, imported, lines, number, upload};
use super::documents::{pdf, session};
use super::verenigingen::{give_role, member, vereniging};
use opencash_money::Cents;

/// Uploads a receipt with what the uploader typed, and returns the new document.
async fn receipt(
    app: &Application,
    a: VerenigingId,
    user: &User,
    typed: &[(&str, &str)],
) -> laravel::Result<DocumentId> {
    app.post("/documenten")
        .acting_as(user)
        .with_session(session(a))
        .form(typed)
        .attach("files[]", Attachment::from_data(pdf(), "factuur.pdf"))
        .await
        .assert_redirect();
    a.scope(async || {
        Ok(Document::query()
            .order_by(Document::id.desc())
            .first_or_fail()
            .await?
            .id)
    })
    .await
}

async fn document(a: VerenigingId, id: DocumentId) -> laravel::Result<Document> {
    a.scope(async || Document::query().filter(Document::id.eq(id)).first_or_fail().await)
        .await
}

// NOTE: owner decision of 2026-12-17 on #344 and docs/ARCHITECTURE.md 4.10: the uploader types the
// amount and the date, and OpenCash proposes the waiting bank line of that amount nearest the date.
#[laravel::test]
async fn a_typed_amount_and_date_propose_the_nearest_bank_line(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let later = [Line(
        -4_050,
        "REF-0003",
        "Synthetische Drukkerij",
        3,
        "Factuur 2026-020",
    )];
    upload(
        &app,
        a,
        &pen,
        camt(&by_iban(&iban(1)), 108_450, "2026-10-01", "2026-10-09", &later, "EUR"),
    )
    .await
    .assert_redirect();
    let stored = lines(a).await?;
    let (early, late) = (stored[1].id, stored[2].id);

    let near_early = receipt(&app, a, &pen, &[("cents", "4050"), ("date", "2026-10-02")]).await?;
    let near_late = receipt(
        &app,
        a,
        &pen,
        &[
            ("cents", "4050"),
            ("date", "2026-10-08"),
            ("counterparty", "Synthetische Drukkerij"),
        ],
    )
    .await?;
    let no_match = receipt(&app, a, &pen, &[("cents", "999")]).await?;
    assert_eq!(
        document(a, near_late).await?.decrypt_counterparty().await?.as_deref(),
        Some("Synthetische Drukkerij")
    );

    // The inbox lists the newest document first.
    app.get("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("inbox.0.id", json!(no_match))
        .equals("inbox.0.proposal", Value::Null)
        .equals("inbox.1.id", json!(near_late))
        .equals("inbox.1.proposal", json!(late))
        .equals("inbox.1.counterparty", "Synthetische Drukkerij")
        .equals("inbox.2.id", json!(near_early))
        .equals("inbox.2.proposal", json!(early));

    Ok(())
}

// NOTE: #344: linking books the bank line with the document in one transaction, with an audit
// record, and a document is linked once.
#[laravel::test]
async fn linking_books_the_line_and_links_the_document_once(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let drukwerk = number(a, "4010").await?;
    let stored = lines(a).await?;
    let id = receipt(&app, a, &pen, &[("cents", "4050")]).await?;
    let book = |line: app::models::BankLineId| {
        app.post(format!("/te-verwerken/{line}/boeking"))
            .acting_as(&pen)
            .with_session(session(a))
            .json(json!({ "account": drukwerk, "description": "Drukwerk", "document": id }))
    };

    book(stored[1].id).await.assert_redirect();
    let linked = document(a, id).await?;
    let line = a
        .scope(async || {
            BankLine::query()
                .filter(BankLine::id.eq(stored[1].id))
                .first_or_fail()
                .await
        })
        .await?;
    assert!(line.journal_entry_id.is_some());
    assert_eq!(
        linked.journal_entry_id, line.journal_entry_id,
        "the document goes with the line's entry"
    );
    a.scope(async || {
        for action in [AuditAction::BankLineProcessed, AuditAction::DocumentLinked] {
            let count = AuditRecord::query()
                .filter(AuditRecord::action.eq(action))
                .count()
                .await?;
            assert_eq!(count, 1, "{action:?} is audited");
        }
        Ok(())
    })
    .await?;

    book(stored[0].id)
        .await
        .assert_invalid_messages(&[("document", "documentLinked")]);
    assert_eq!(
        lines(a).await?[0].journal_entry_id,
        None,
        "the other line stays unbooked when its document is linked already"
    );
    assert_eq!(
        a.scope(async || JournalEntry::query().count().await).await?,
        1,
        "the refused line posts no entry"
    );

    // The archive finds the document by the bank line's counterparty.
    app.get("/documenten?tegenpartij=drukkerij")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("archive", 1)
        .equals("archive.0.counterparty", "Synthetische Drukkerij");
    app.get("/documenten?tegenpartij=catering")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("archive", 0);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5: who may book types the details; only the penningmeester books a
// bank line, so only the penningmeester links through one; read roles change nothing.
#[laravel::test]
async fn only_bookers_type_details_and_only_the_penningmeester_links(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let drukwerk = number(a, "4010").await?;
    let id = receipt(&app, a, &pen, &[]).await?;
    let line = lines(a).await?[1].id;
    let (booker, readers) = a
        .scope(async || {
            let booker = member("bestuurslid").await?;
            give_role(&pen, booker.id, Grant::Bestuur).await?;
            Role::set_may_book(&pen, booker.id, true).await?;
            let kas = member("kas").await?;
            give_role(
                &pen,
                kas.id,
                Grant::Kascommissie {
                    appointed_on: laravel::time::civil::date(2026, 10, 1),
                },
            )
            .await?;
            let aspirant = member("aspirant").await?;
            give_role(&pen, aspirant.id, Grant::AspirantPenningmeester).await?;
            Ok((booker, vec![kas, aspirant, member("lid").await?]))
        })
        .await?;
    let describe = |user: &User| {
        app.put(format!("/documenten/{id}/gegevens"))
            .acting_as(user)
            .with_session(session(a))
            .json(json!({ "cents": 4050, "date": "2026-10-01", "counterparty": "Drukkerij" }))
    };
    let link = |user: &User| {
        app.post(format!("/te-verwerken/{line}/boeking"))
            .acting_as(user)
            .with_session(session(a))
            .json(json!({ "account": drukwerk, "description": "Drukwerk", "document": id }))
    };

    for reader in &readers {
        describe(reader).await.assert_forbidden();
        link(reader).await.assert_forbidden();
    }
    link(&booker).await.assert_forbidden();
    describe(&booker).await.assert_redirect();
    let described = document(a, id).await?;
    assert_eq!(
        (
            described.cents.map(Cents::get),
            described.dated_on.map(|date| date.to_string())
        ),
        (Some(4050), Some("2026-10-01".to_owned()))
    );
    assert_eq!(described.journal_entry_id, None);
    app.get("/documenten")
        .acting_as(&booker)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("bank", Value::Null);

    link(&pen).await.assert_redirect();
    describe(&pen)
        .await
        .assert_invalid_messages(&[("document", "documentLinked")]);

    Ok(())
}

#[laravel::test]
async fn another_vereniging_links_or_describes_no_document(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen_a) = imported(&app, "A", 1).await?;
    let id = receipt(&app, a, &pen_a, &[("cents", "4050")]).await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    super::bank_import::register(&app, b, &pen_b, 7).await.assert_redirect();
    upload(
        &app,
        b,
        &pen_b,
        camt(&by_iban(&iban(7)), 100_000, "2026-09-30", "2026-10-01", &LINES, "EUR"),
    )
    .await
    .assert_redirect();
    let line_b = lines(b).await?[1].id;
    let drukwerk = number(b, "4010").await?;

    app.put(format!("/documenten/{id}/gegevens"))
        .acting_as(&pen_b)
        .with_session(session(b))
        .json(json!({ "cents": 1 }))
        .await
        .assert_not_found();
    app.post(format!("/te-verwerken/{line_b}/boeking"))
        .acting_as(&pen_b)
        .with_session(session(b))
        .json(json!({ "account": drukwerk, "description": "Drukwerk", "document": id }))
        .await
        .assert_not_found();
    assert_eq!(lines(b).await?[1].journal_entry_id, None, "nothing is booked");
    let kept = document(a, id).await?;
    assert_eq!((kept.cents.map(Cents::get), kept.journal_entry_id), (Some(4050), None));

    Ok(())
}
