// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::io::Cursor;

use app::mail::{DeclaratieMail, DeclaratieNotice};
use app::models::{
    Account, AuditAction, AuditRecord, BankLine, BtwPlicht, BtwStatus, Declaratie, DeclaratieKind, DeclaratieStatus,
    Document, JournalEntry, JournalLine, Kostenplaats, Subkostenplaats, User, Vereniging, VerenigingId,
};
use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::mail;
use laravel::queue;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::{Value, json};

use super::bank_import::{Line, by_iban, camt, iban, register, upload};
use super::corrections::btw_per_rubriek;
use super::database::check_now;
use super::documents::{claimed_png, locked_pdf, session, stored};
use super::roles::Cast;
use super::verenigingen::vereniging;
use opencash_money::Cents;

pub(crate) const DECLARATIES: &str = "/declaraties";

/// A small synthetic photo of a receipt.
pub(crate) fn photo() -> Vec<u8> {
    let image = RgbImage::from_fn(60, 90, |x, _| {
        if x % 2 == 0 {
            Rgb([250, 250, 245])
        } else {
            Rgb([20, 20, 20])
        }
    });
    let mut png = Vec::new();
    DynamicImage::ImageRgb8(image)
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .expect("a PNG encodes");
    png
}

/// Hands in a declaratie of `cents` with the synthetic IBAN `number` as `user`.
pub(crate) async fn submit(app: &Application, a: VerenigingId, user: &User, cents: i64, number: u64) -> TestResponse {
    let (cents, iban) = (cents.to_string(), iban(number));
    app.post(DECLARATIES)
        .acting_as(user)
        .with_session(session(a))
        .form([
            ("date", "2026-10-05"),
            ("cents", cents.as_str()),
            ("description", "Boodschappen borrel"),
            ("iban", iban.as_str()),
            ("holder", "Synthetisch Lid"),
            // The expense lies more than 60 days back, so it comes with a reason.
            ("late_reason", "Bon pas later gevonden"),
        ])
        .attach("receipt", Attachment::from_data(photo(), "bon.png"))
        .await
}

/// The page prop `name`, or null.
pub(crate) fn prop(response: &TestResponse, name: &str) -> Value {
    response.assert_inertia().prop(name).cloned().unwrap_or(Value::Null)
}

pub(crate) async fn get(app: &Application, a: VerenigingId, user: &User, path: &str) -> TestResponse {
    app.get(path).acting_as(user).with_session(session(a)).await
}

pub(crate) async fn post(app: &Application, a: VerenigingId, user: &User, path: &str, body: Value) -> TestResponse {
    app.post(path)
        .acting_as(user)
        .with_session(session(a))
        .from(path)
        .json(body)
        .await
}

pub(crate) async fn last(a: VerenigingId) -> laravel::Result<Declaratie> {
    a.scope(async || {
        Declaratie::query()
            .order_by(Declaratie::id.desc())
            .first_or_fail()
            .await
    })
    .await
}

pub(crate) async fn account(a: VerenigingId, number: &str) -> laravel::Result<i64> {
    a.scope(async || {
        Ok(Account::query()
            .filter(Account::number.eq(number))
            .first_or_fail()
            .await?
            .id
            .into())
    })
    .await
}

/// The id of the standard kostenplaats Algemeen of `a`.
pub(crate) async fn algemeen(a: VerenigingId) -> laravel::Result<String> {
    a.scope(async || {
        Ok(Kostenplaats::query()
            .order_by(Kostenplaats::number)
            .first_or_fail()
            .await?
            .id
            .to_string())
    })
    .await
}

async fn approval(a: VerenigingId, cost: i64) -> laravel::Result<Value> {
    Ok(json!({ "account": cost, "kind": "aankoop", "kostenplaats": algemeen(a).await? }))
}

// NOTE: docs/ARCHITECTURE.md 4.5 (owner, 2026-12-16): every member hands in a declaratie; nothing
// is booked; the IBAN and description are stored encrypted; the member gets an e-mail.
#[laravel::test]
async fn a_member_without_a_role_submits_and_nothing_is_booked(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;

    let response = submit(&app, a, &cast.lid, 3495, 7).await;
    let declaratie = last(a).await?;
    response.assert_redirect_to(format!("{DECLARATIES}/{}", declaratie.id));
    assert_eq!(
        (
            declaratie.status,
            declaratie.cents.get(),
            declaratie.submitted_by,
            declaratie.new_iban
        ),
        (DeclaratieStatus::Ingediend, 3495, cast.lid.id, true)
    );
    let sealed = declaratie.iban.clone().expect("an IBAN");
    let plain = iban(7);
    assert!(
        !sealed.windows(plain.len()).any(|part| part == plain.as_bytes()),
        "the IBAN is encrypted"
    );
    assert_eq!(declaratie.payee().await?.expect("a payee").iban, plain);
    a.scope(async || {
        assert_eq!(
            JournalEntry::query().count().await?,
            0,
            "nothing is booked on submission"
        );
        assert_eq!(Document::unlinked(a).await?, 0, "the receipt waits outside Documenten");
        let actions: Vec<AuditAction> = AuditRecord::query()
            .filter(AuditRecord::subject_id.eq(i64::from(declaratie.id)))
            .get()
            .await?
            .into_iter()
            .map(|record| record.action)
            .collect();
        assert!(actions.contains(&AuditAction::DeclaratieSubmitted));
        Ok(())
    })
    .await?;

    let pushed = queue.pushed::<DeclaratieNotice>();
    assert_eq!(pushed.len(), 1);
    let job = pushed[0].job();
    assert_eq!((job.vereniging, job.declaratie), (a, declaratie.id));
    let payload = format!("{job:?}");
    for plaintext in ["Boodschappen", plain.as_str(), "3495", "34,95"] {
        assert!(!payload.contains(plaintext), "{plaintext} in {payload}");
    }
    let mail = mail::fake();
    app.job(DeclaratieNotice { ..*job }).await.assert_succeeded();
    mail.assert_sent_times::<DeclaratieMail>(1);
    // NOTE: the owner's decision on #661: the e-mail names the declaratie and its amount.
    mail.assert_sent_where::<DeclaratieMail>(|notice| {
        notice.has_to("lid@example.test")
            && notice
                .text()
                .is_some_and(|text| text.contains("Boodschappen borrel") && text.contains("€ 34,95"))
    });

    // The same IBAN again is not new; another one is.
    submit(&app, a, &cast.lid, 1200, 7).await.assert_redirect();
    assert!(!last(a).await?.new_iban);
    submit(&app, a, &cast.lid, 1200, 8).await.assert_redirect();
    assert!(last(a).await?.new_iban);
    Ok(())
}

// NOTE: ISO 13616 and ISO 7064 MOD 97-10: an IBAN with wrong check digits is refused.
#[laravel::test]
async fn an_iban_that_fails_its_check_and_a_missing_receipt_are_refused(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let (a, pen) = vereniging(&app, "A").await?;
    let mut wrong = iban(7);
    wrong.replace_range(2..4, if &wrong[2..4] == "11" { "12" } else { "11" });

    app.post(DECLARATIES)
        .acting_as(&pen)
        .with_session(session(a))
        .from(DECLARATIES)
        .form([
            ("date", "2026-10-05"),
            ("cents", "500"),
            ("description", "Plakband"),
            ("iban", wrong.as_str()),
            ("holder", "Pen"),
        ])
        .attach("receipt", Attachment::from_data(photo(), "bon.png"))
        .await
        .assert_invalid_messages(&[("iban", "iban")]);
    app.post(DECLARATIES)
        .acting_as(&pen)
        .with_session(session(a))
        .from(DECLARATIES)
        .form([
            ("date", "2026-10-05"),
            ("cents", "500"),
            ("description", "Plakband"),
            ("iban", iban(7).as_str()),
            ("holder", "Pen"),
        ])
        .await
        .assert_invalid(&["receipt"]);
    app.post(DECLARATIES)
        .acting_as(&pen)
        .with_session(session(a))
        .from(DECLARATIES)
        .form([
            ("date", "2026-10-05"),
            ("cents", "500"),
            ("description", "Plakband"),
            ("reuse", "1"),
        ])
        .attach("receipt", Attachment::from_data(photo(), "bon.png"))
        .await
        .assert_invalid_messages(&[("iban", "required")]);
    assert_eq!(a.scope(async || Declaratie::query().count().await).await?, 0);
    Ok(())
}

#[laravel::test]
async fn a_receipt_photo_too_large_to_decode_is_refused_with_its_own_message(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let (a, pen) = vereniging(&app, "A").await?;

    app.post(DECLARATIES)
        .acting_as(&pen)
        .with_session(session(a))
        .from(DECLARATIES)
        .form([
            ("date", "2026-10-05"),
            ("cents", "500"),
            ("description", "Plakband"),
            ("iban", iban(7).as_str()),
            ("holder", "Pen"),
        ])
        .attach("receipt", Attachment::from_data(claimed_png(20_000, 100), "bon.png"))
        .await
        .assert_invalid_messages(&[("receipt", "documentPixels")]);
    assert_eq!(a.scope(async || Declaratie::query().count().await).await?, 0);
    Ok(())
}

#[laravel::test]
async fn a_refused_receipt_keeps_no_declaratie_and_no_document(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let _queue = queue::fake();
    let (a, pen) = vereniging(&app, "A").await?;

    for (bytes, name, message) in [
        (
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_vec(),
            "bon.png",
            "documentKind",
        ),
        (b"\x89PNG\r\n\x1a\nbroken".to_vec(), "kapot.png", "documentUnreadable"),
        (locked_pdf(), "bon.pdf", "documentLocked"),
    ] {
        app.post(DECLARATIES)
            .acting_as(&pen)
            .with_session(session(a))
            .from(DECLARATIES)
            .form([
                ("date", "2026-10-05"),
                ("cents", "500"),
                ("description", "Plakband"),
                ("iban", iban(7).as_str()),
                ("holder", "Pen"),
            ])
            .attach("receipt", Attachment::from_data(bytes, name))
            .await
            .assert_redirect_to(DECLARATIES)
            .assert_invalid_messages(&[("receipt", message)])
            .assert_session_has_input("description", "Plakband");
    }
    assert!(stored(&disk).await?.is_empty(), "no file stays in the storage");
    a.scope(async || {
        assert_eq!(Declaratie::query().count().await?, 0);
        assert_eq!(Document::query().count().await?, 0);
        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.5: the IBAN is reused only when the submitter chooses.
#[laravel::test]
async fn the_last_iban_is_reused_only_on_request(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    submit(&app, a, &cast.lid, 1000, 9).await.assert_redirect();

    let page = get(&app, a, &cast.lid, DECLARATIES).await;
    page.assert_ok();
    let previous = prop(&page, "previous");
    let end = &iban(9)[14..];
    assert_eq!(previous["iban"]["end"], end);
    assert!(
        !previous.to_string().contains(&iban(9)),
        "the page never holds the whole IBAN"
    );

    app.post(DECLARATIES)
        .acting_as(&cast.lid)
        .with_session(session(a))
        .form([
            ("date", "2026-10-06"),
            ("cents", "800"),
            ("description", "Taxi"),
            ("reuse", "1"),
            ("late_reason", "Bon pas later gevonden"),
        ])
        .attach("receipt", Attachment::from_data(photo(), "bon.png"))
        .await
        .assert_redirect();
    let reused = last(a).await?;
    let payee = reused.payee().await?.expect("a payee");
    assert_eq!(
        (payee.iban, payee.holder, reused.new_iban),
        (iban(9), "Synthetisch Lid".to_owned(), false)
    );
    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.4 and 4.5, BW 2:48 lid 2: a member reaches only the own
// declaraties; the penningmeester, the aspirant-penningmeester and the kascommissie read them
// all, and only the penningmeester decides.
#[laravel::test]
async fn each_role_reaches_only_what_it_may(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    submit(&app, a, &cast.lid, 3495, 7).await.assert_redirect();
    let declaratie = last(a).await?;
    let page = format!("{DECLARATIES}/{}", declaratie.id);
    let receipt = format!("{page}/bon/1");
    let cost = account(a, "4010").await?;

    // The submitter sees the own declaratie with the IBAN masked and its receipt.
    let own = get(&app, a, &cast.lid, &page).await;
    own.assert_ok();
    assert!(!prop(&own, "declaratie").to_string().contains(&iban(7)));
    assert!(prop(&own, "review").is_null());
    get(&app, a, &cast.lid, &receipt)
        .await
        .assert_ok()
        .assert_header("content-type", "image/jpeg");

    for reader in [&cast.pen, &cast.aspirant, &cast.kascommissie] {
        let shown = get(&app, a, reader, &page).await;
        shown.assert_ok();
        assert!(prop(&shown, "declaratie").to_string().contains(&iban(7)[..4]));
        get(&app, a, reader, &receipt).await.assert_ok();
        let queue = get(&app, a, reader, "/declaraties/beoordelen").await;
        queue.assert_ok();
        // Only the penningmeester gets what a review chooses from.
        let books = reader.id == cast.pen.id;
        assert_eq!(!prop(&queue, "choices").is_null(), books);
        assert_eq!(!prop(&queue, "queue")[0]["assessment"].is_null(), books);
    }
    // Another member and the bestuur, who holds no IBAN right, do not.
    let other = a.scope(async || super::verenigingen::member("ander").await).await?;
    for outsider in [&other, &cast.bestuurslid] {
        get(&app, a, outsider, &page).await.assert_forbidden();
        get(&app, a, outsider, &receipt).await.assert_forbidden();
        get(&app, a, outsider, "/declaraties/beoordelen")
            .await
            .assert_forbidden();
    }
    get(&app, a, &cast.lid, "/declaraties/beoordelen")
        .await
        .assert_forbidden();

    // Only the penningmeester approves or rejects.
    for reader in [&cast.lid, &cast.aspirant, &cast.kascommissie, &cast.bestuurslid] {
        post(
            &app,
            a,
            reader,
            &format!("{page}/goedkeuring"),
            approval(a, cost).await?,
        )
        .await
        .assert_forbidden();
        post(
            &app,
            a,
            reader,
            &format!("{page}/afwijzing"),
            json!({ "reason": "Nee" }),
        )
        .await
        .assert_forbidden();
    }
    assert_eq!(last(a).await?.status, DeclaratieStatus::Ingediend);
    Ok(())
}

#[laravel::test]
async fn a_declaratie_of_another_vereniging_is_not_found(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    submit(&app, cast.id, &cast.lid, 3495, 7).await.assert_redirect();
    let declaratie = last(cast.id).await?;
    let page = format!("{DECLARATIES}/{}", declaratie.id);
    let cost = account(b, "4010").await?;

    get(&app, b, &pen_b, &page).await.assert_not_found();
    get(&app, b, &pen_b, &format!("{page}/bon/1")).await.assert_not_found();
    post(
        &app,
        b,
        &pen_b,
        &format!("{page}/goedkeuring"),
        approval(b, cost).await?,
    )
    .await
    .assert_not_found();
    let queue = get(&app, b, &pen_b, "/declaraties/beoordelen").await;
    queue.assert_ok();
    assert_eq!(prop(&queue, "queue"), json!([]));
    Ok(())
}

// NOTE: owner, 2026-12-20 (#1287): a declaratie is booked only on what the penningmeester chose;
// no standard kostenplaats, no subkostenplaats and no btw is filled in for a missing choice.
#[laravel::test]
async fn an_approval_without_a_chosen_kostenplaats_subkostenplaats_or_btw_is_refused(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let (bar, gala) = a
        .scope(async || {
            BtwStatus::set(&cast.pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await?;
            Vereniging::set_subkostenplaatsen(&cast.pen, true).await?;
            let bar = Kostenplaats::seed(a, 230, "Bar").await?.id;
            let gala = Subkostenplaats::add(&cast.pen, bar, "Gala").await?.id;
            Ok((bar.to_string(), gala.to_string()))
        })
        .await?;
    submit(&app, a, &cast.lid, 3630, 7).await.assert_redirect();
    let page = format!("{DECLARATIES}/{}/goedkeuring", last(a).await?.id);
    let cost = account(a, "4010").await?;

    for (body, field) in [
        (
            json!({ "account": cost, "kind": "aankoop", "btw": "geen" }),
            "kostenplaats",
        ),
        (
            json!({ "account": cost, "kind": "aankoop", "kostenplaats": bar, "btw": "geen" }),
            "subkostenplaats",
        ),
        (
            json!({ "account": cost, "kind": "aankoop", "kostenplaats": bar, "subkostenplaats": gala }),
            "btw",
        ),
    ] {
        post(&app, a, &cast.pen, &page, body)
            .await
            .assert_invalid_messages(&[(field, "required")]);
    }
    assert_eq!(last(a).await?.status, DeclaratieStatus::Ingediend);

    post(
        &app,
        a,
        &cast.pen,
        &page,
        json!({ "account": cost, "kind": "aankoop", "kostenplaats": bar, "subkostenplaats": gala, "btw": "geen" }),
    )
    .await
    .assert_redirect();
    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5 "Boeken van een declaratie": the cost on its kostenplaats against
// Te betalen declaraties, on the date of the expense; Wet OB 1968 art. 35a: without an invoice the
// btw stays in the cost.
#[laravel::test]
async fn approval_books_the_cost_against_te_betalen_declaraties_with_the_receipt(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    submit(&app, a, &cast.lid, 3495, 7).await.assert_redirect();
    let declaratie = last(a).await?;
    let page = format!("{DECLARATIES}/{}", declaratie.id);
    let (cost, payable) = (account(a, "4010").await?, account(a, "1410").await?);

    let review = get(&app, a, &cast.pen, &page).await;
    assert_eq!(prop(&review, "review")["assessment"]["simplified"], true);
    // A tariff without the invoice ticked books the whole amount as cost.
    post(
        &app,
        a,
        &cast.pen,
        &format!("{page}/goedkeuring"),
        json!({ "account": cost, "kind": "eigen_kosten", "kostenplaats": algemeen(a).await?, "btw": "hoog", "btw_cents": 606 }),
    )
    .await
    .assert_redirect();
    check_now().await?;

    let approved = last(a).await?;
    assert_eq!(
        (approved.status, approved.kind, approved.decided_by),
        (
            DeclaratieStatus::Goedgekeurd,
            Some(DeclaratieKind::EigenKosten),
            Some(cast.pen.id)
        )
    );
    let entry = approved.journal_entry_id.expect("an entry");
    a.scope(async || {
        let entry = JournalEntry::find_or_fail(entry).await?;
        assert_eq!(entry.booked_on.to_string(), "2026-10-05");
        let lines: Vec<(i64, i64, Option<String>)> = JournalLine::query()
            .filter(JournalLine::journal_entry_id.eq(entry.id))
            .order_by(JournalLine::id)
            .get()
            .await?
            .into_iter()
            .map(|line| (i64::from(line.account_id), line.amount.get(), line.btw_code))
            .collect();
        assert_eq!(lines, [(cost, 3495, None), (payable, -3495, None)]);
        let receipt = Document::find_or_fail(declaratie.document_id.expect("a receipt")).await?;
        assert_eq!(receipt.journal_entry_id, Some(entry.id), "the entry gets the receipt");
        Ok(())
    })
    .await?;

    // A decided declaratie is decided once.
    post(
        &app,
        a,
        &cast.pen,
        &format!("{page}/goedkeuring"),
        approval(a, cost).await?,
    )
    .await
    .assert_invalid_messages(&[("account", "declaratieDecided")]);
    post(
        &app,
        a,
        &cast.pen,
        &format!("{page}/afwijzing"),
        json!({ "reason": "Te laat" }),
    )
    .await
    .assert_invalid_messages(&[("reason", "declaratieDecided")]);
    let shown = get(&app, a, &cast.lid, &page).await;
    assert_eq!(
        prop(&shown, "declaratie")["lines"],
        json!([]),
        "the member sees no booking lines"
    );
    Ok(())
}

// NOTE: Wet OB 1968 art. 15 lid 1 and art. 35a, GSP OB aangifte & Suppletie 2025_3 rubriek 5b: the
// btw on an invoice a declaratie repays is voorbelasting of the tijdvak it is booked in.
#[laravel::test]
async fn the_btw_of_an_approved_invoice_reaches_the_aangifte(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    a.scope(async || BtwStatus::set(&cast.pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await)
        .await?;
    submit(&app, a, &cast.lid, 3630, 7).await.assert_redirect();
    let declaratie = last(a).await?;
    let cost = account(a, "4010").await?;
    let queue = get(&app, a, &cast.pen, "/declaraties/beoordelen").await;
    assert_eq!(prop(&queue, "queue")[0]["assessment"]["btw"], true);

    post(
        &app,
        a,
        &cast.pen,
        &format!("{DECLARATIES}/{}/goedkeuring", declaratie.id),
        json!({ "account": cost, "kind": "aankoop", "kostenplaats": algemeen(a).await?, "btw": "hoog", "invoice": true }),
    )
    .await
    .assert_redirect();
    check_now().await?;

    assert_eq!(btw_per_rubriek(a).await?, [("5b".to_owned(), 630)]);
    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5: a declaratie of the penningmeester is approved by a second person.
#[laravel::test]
async fn nobody_decides_on_their_own_declaratie(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let (a, pen) = vereniging(&app, "A").await?;
    submit(&app, a, &pen, 2500, 7).await.assert_redirect();
    let declaratie = last(a).await?;
    let page = format!("{DECLARATIES}/{}", declaratie.id);
    let cost = account(a, "4010").await?;

    assert!(prop(&get(&app, a, &pen, &page).await, "review").is_null());
    let queue = get(&app, a, &pen, "/declaraties/beoordelen").await;
    assert_eq!(prop(&queue, "queue")[0]["own"], true);
    assert!(prop(&queue, "queue")[0]["assessment"].is_null());
    post(&app, a, &pen, &format!("{page}/goedkeuring"), approval(a, cost).await?)
        .await
        .assert_forbidden();
    post(
        &app,
        a,
        &pen,
        &format!("{page}/afwijzing"),
        json!({ "reason": "Eigen" }),
    )
    .await
    .assert_forbidden();

    // The database refuses it too.
    let refused = a
        .scope(async || {
            db::query!(
                "UPDATE declaraties SET status = 'afgewezen', decided_by = submitted_by, decided_at = now(),
                        reason = description WHERE id = {declaratie.id}"
            )
            .update()
            .await
        })
        .await;
    assert!(refused.is_err(), "the check refuses a decision by the submitter");
    Ok(())
}

// NOTE: Wet OB 1968 art. 15: only a btw-plichtige vereniging deducts voorbelasting, so only its
// review asks for the btw on the bon.
#[laravel::test]
async fn the_review_asks_no_btw_of_a_vereniging_that_is_not_btw_plichtig(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    submit(&app, a, &cast.lid, 3495, 7).await.assert_redirect();
    let page = format!("{DECLARATIES}/{}", last(a).await?.id);

    let queue = get(&app, a, &cast.pen, "/declaraties/beoordelen").await;
    assert_eq!(prop(&queue, "queue")[0]["assessment"]["btw"], false);
    assert_eq!(
        prop(&get(&app, a, &cast.pen, &page).await, "review")["assessment"]["btw"],
        false
    );
    Ok(())
}

#[laravel::test]
async fn a_rejection_needs_a_reason_and_books_nothing(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    submit(&app, a, &cast.lid, 4500, 7).await.assert_redirect();
    let page = format!("{DECLARATIES}/{}", last(a).await?.id);

    post(
        &app,
        a,
        &cast.pen,
        &format!("{page}/afwijzing"),
        json!({ "reason": "  " }),
    )
    .await
    .assert_invalid_messages(&[("reason", "required")]);
    post(
        &app,
        a,
        &cast.pen,
        &format!("{page}/afwijzing"),
        json!({ "reason": "Geen bon" }),
    )
    .await
    .assert_redirect();
    let rejected = last(a).await?;
    assert_eq!(rejected.status, DeclaratieStatus::Afgewezen);
    assert_eq!(rejected.decrypt_reason().await?.as_deref(), Some("Geen bon"));
    assert_eq!(a.scope(async || JournalEntry::query().count().await).await?, 0);

    let own = get(&app, a, &cast.lid, DECLARATIES).await;
    assert_eq!(prop(&own, "declaraties")[0]["reason"], "Geen bon");
    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5: the repayment's bank line books Te betalen declaraties against
// the bank and closes the declaratie.
#[laravel::test]
async fn the_repayment_bank_line_is_proposed_and_closes_the_declaratie(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    submit(&app, a, &cast.lid, 3495, 7).await.assert_redirect();
    let declaratie = last(a).await?;
    let (cost, payable) = (account(a, "4010").await?, account(a, "1410").await?);
    post(
        &app,
        a,
        &cast.pen,
        &format!("{DECLARATIES}/{}/goedkeuring", declaratie.id),
        approval(a, cost).await?,
    )
    .await
    .assert_redirect();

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
            &[
                Line(-3495, "REF-0001", "Synthetisch Lid", 7, "Declaratie"),
                Line(-1000, "REF-0002", "Synthetisch Lid", 7, "Iets anders"),
            ],
            "EUR",
        ),
    )
    .await
    .assert_redirect();
    let waiting = get(&app, a, &cast.pen, "/te-verwerken").await;
    let lines = prop(&waiting, "lines");
    assert_eq!(lines[0]["proposal"]["declaratie"], json!(declaratie.id));
    assert_eq!(lines[0]["proposal"]["account"], json!(payable));
    assert!(
        lines[1]["proposal"].get("declaratie").is_none(),
        "another amount repays nothing"
    );

    let line = a
        .scope(async || {
            BankLine::query()
                .filter(BankLine::cents.eq(Cents::new(-1000)?))
                .first_or_fail()
                .await
        })
        .await?;
    post(
        &app,
        a,
        &cast.pen,
        &format!("/te-verwerken/{}/boeking", line.id),
        json!({ "account": payable, "description": "Declaratie", "declaratie": declaratie.id }),
    )
    .await
    .assert_invalid_messages(&[("declaratie", "declaratieAmount")]);

    let line = a
        .scope(async || {
            BankLine::query()
                .filter(BankLine::cents.eq(Cents::new(-3495)?))
                .first_or_fail()
                .await
        })
        .await?;
    post(
        &app,
        a,
        &cast.pen,
        &format!("/te-verwerken/{}/boeking", line.id),
        json!({ "account": payable, "description": "Declaratie", "declaratie": declaratie.id }),
    )
    .await
    .assert_redirect();
    check_now().await?;
    let paid = last(a).await?;
    assert_eq!(paid.status, DeclaratieStatus::Uitbetaald);
    assert!(paid.paid_entry_id.is_some());
    let shown = get(&app, a, &cast.lid, &format!("{DECLARATIES}/{}", declaratie.id)).await;
    assert_eq!(prop(&shown, "declaratie")["history"][2]["status"], "uitbetaald");
    Ok(())
}

fn tight_limit() -> Application {
    app::testing::configure()
        .with_envs([("DECLARATIE_LIMIT_PER_USER", "2")])
        .create()
}

// NOTE: ASVS 5.0 2.4.1: anti-automation on submissions, per user.
#[laravel::test(app = tight_limit)]
async fn submissions_are_limited_per_user(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;

    submit(&app, a, &cast.lid, 100, 7).await.assert_redirect();
    submit(&app, a, &cast.lid, 100, 7).await.assert_redirect();
    submit(&app, a, &cast.lid, 100, 7).await.assert_status(429);
    submit(&app, a, &cast.pen, 100, 7).await.assert_redirect();
    assert_eq!(a.scope(async || Declaratie::query().count().await).await?, 3);
    Ok(())
}

#[laravel::test]
async fn the_overview_and_menu_show_declaraties_to_each_role(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    submit(&app, a, &cast.lid, 3495, 7).await.assert_redirect();

    let home = get(&app, a, &cast.lid, "/home").await;
    assert_eq!(prop(&home, "declaraties"), json!({ "open": 1, "href": "/declaraties" }));
    let pen = get(&app, a, &cast.pen, "/home").await;
    let todo = prop(&pen, "ledger")["todo"].to_string();
    assert!(todo.contains("/declaraties/beoordelen"), "{todo}");
    let menu = prop(&pen, "shell")["navigation"].to_string();
    assert!(menu.contains("beoordelen"), "{menu}");
    let menu = prop(&home, "shell")["navigation"].to_string();
    assert!(menu.contains("/declaraties") && !menu.contains("beoordelen"), "{menu}");
    Ok(())
}

// NOTE: BW 2:48 lid 2: the kascommissie checks every declaratie of the boekjaar, decided ones too.
#[laravel::test]
async fn whoever_reads_every_declaratie_lists_the_boekjaar_by_status(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    submit(&app, a, &cast.lid, 3495, 7).await.assert_redirect();
    submit(&app, a, &cast.bestuurslid, 4500, 8).await.assert_redirect();
    let rejected = last(a).await?.id;
    post(
        &app,
        a,
        &cast.pen,
        &format!("{DECLARATIES}/{rejected}/afwijzing"),
        json!({ "reason": "Geen bon" }),
    )
    .await
    .assert_redirect();
    // An expense before the first boekjaar belongs to none of its lists.
    app.post(DECLARATIES)
        .acting_as(&cast.lid)
        .with_session(session(a))
        .form([
            ("date", "2026-08-15"),
            ("cents", "999"),
            ("description", "Voor het boekjaar"),
            ("iban", iban(7).as_str()),
            ("holder", "Synthetisch Lid"),
            ("late_reason", "Bon pas later gevonden"),
        ])
        .attach("receipt", Attachment::from_data(photo(), "bon.png"))
        .await
        .assert_redirect();

    for reader in [&cast.pen, &cast.aspirant, &cast.kascommissie] {
        let all = get(&app, a, reader, "/declaraties/alle").await;
        all.assert_ok();
        assert_eq!(prop(&all, "table")["facets"]["status"]["counts"]["afgewezen"], 1);
        assert_eq!(prop(&all, "table")["facets"]["status"]["counts"]["ingediend"], 1);
        assert_eq!(prop(&all, "people").as_array().map(Vec::len), Some(2));
        let rows = prop(&all, "rows");
        let statuses: Vec<_> = rows
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| row["status"].clone())
            .collect();
        assert_eq!(statuses, [json!("afgewezen"), json!("ingediend")]);
        assert_eq!(rows[0]["href"], format!("{DECLARATIES}/{rejected}"));
        assert_eq!(rows[1]["cents"], 3495);
        assert!(rows[1]["iban"].to_string().contains(&iban(7)[..4]), "{rows}");

        let only = get(&app, a, reader, "/declaraties/alle?status[]=afgewezen").await;
        let rows = prop(&only, "rows");
        assert_eq!(rows.as_array().map(Vec::len), Some(1));
        assert_eq!(rows[0]["cents"], 4500);
        let cheapest = get(&app, a, reader, "/declaraties/alle?sort=bedrag&dir=asc").await;
        assert_eq!(prop(&cheapest, "rows")[0]["cents"], 3495);
        let mut each = 0;
        for person in prop(&all, "people").as_array().into_iter().flatten() {
            let theirs = get(
                &app,
                a,
                reader,
                &format!("/declaraties/alle?persoon[]={}", person["id"]),
            )
            .await;
            let rows = prop(&theirs, "rows").as_array().map_or(0, Vec::len);
            assert_eq!(
                prop(&all, "table")["facets"]["persoon"]["counts"][person["id"].to_string()],
                rows
            );
            each += rows;
        }
        assert_eq!(each, 2, "every declaratie is someone's");
        let none = get(&app, a, reader, "/declaraties/alle?zoek=lustrum").await;
        assert_eq!(prop(&none, "rows"), json!([]));
    }
    let menu = prop(&get(&app, a, &cast.kascommissie, "/home").await, "shell")["navigation"].to_string();
    assert!(menu.contains("/declaraties/alle"), "{menu}");
    Ok(())
}

#[laravel::test]
async fn the_list_of_every_declaratie_is_refused_without_the_right(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    submit(&app, a, &cast.lid, 3495, 7).await.assert_redirect();
    for outsider in [&cast.lid, &cast.bestuurslid] {
        get(&app, a, outsider, "/declaraties/alle").await.assert_forbidden();
        let menu = prop(&get(&app, a, outsider, "/home").await, "shell")["navigation"].to_string();
        assert!(!menu.contains("/declaraties/alle"), "{menu}");
    }

    // The penningmeester of another vereniging sees none of them, and not its boekjaar.
    let (b, pen_b) = vereniging(&app, "B").await?;
    let other = get(&app, b, &pen_b, "/declaraties/alle").await;
    other.assert_ok();
    assert_eq!(prop(&other, "rows"), json!([]));
    let boekjaar_a = prop(&get(&app, a, &cast.pen, "/declaraties/alle").await, "shell")["boekjaar"]["shown"].clone();
    get(&app, b, &pen_b, &format!("/declaraties/alle?boekjaar={boekjaar_a}"))
        .await
        .assert_not_found();
    Ok(())
}

/// Runs `statement` on the declaratie `id` of `a` as the app's user, in a transaction of its own,
/// and returns the database's refusal.
async fn rewrite(a: VerenigingId, id: impl std::fmt::Display, statement: &str) -> Option<String> {
    let sql = format!("UPDATE declaraties SET {statement} WHERE id = {id}");
    a.scope(async || {
        db::transaction(async |tx| tx.query(db::AssertSqlSafe(sql.as_str())).unprepared().await.map(drop)).await
    })
    .await
    .err()
    .map(|error| error.to_string())
}

// NOTE: docs/ARCHITECTURE.md 4.5 and reliability.md: what a member handed in and the reason of a
// rejection never change in the database; only a rejected declaratie loses its receipt, IBAN and
// holder, all at once.
#[laravel::test]
async fn what_was_handed_in_and_the_reason_are_kept(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    submit(&app, a, &cast.lid, 1500, 7).await.assert_redirect();
    let waiting = last(a).await?.id;
    submit(&app, a, &cast.lid, 2500, 7).await.assert_redirect();
    let approved = last(a).await?.id;
    post(
        &app,
        a,
        &cast.pen,
        &format!("{DECLARATIES}/{approved}/goedkeuring"),
        approval(a, account(a, "4010").await?).await?,
    )
    .await
    .assert_redirect();
    submit(&app, a, &cast.lid, 3500, 7).await.assert_redirect();
    let rejected = last(a).await?.id;
    post(
        &app,
        a,
        &cast.pen,
        &format!("{DECLARATIES}/{rejected}/afwijzing"),
        json!({ "reason": "Geen bon" }),
    )
    .await
    .assert_redirect();

    let kept = "what was handed in is kept";
    let handed_in = [
        "description = description || '\\x00'::bytea",
        "iban = iban || '\\x00'::bytea",
        "holder = holder || '\\x00'::bytea",
        "iban_index = iban_index || '\\x00'::bytea",
        "iban = holder, holder = iban",
    ];
    for id in [waiting, approved, rejected] {
        for statement in handed_in {
            let refused = rewrite(a, id, statement).await;
            assert!(
                refused.as_deref().is_some_and(|refused| refused.contains(kept)),
                "{statement} on declaratie {id}: {refused:?}"
            );
        }
    }
    for statement in [
        "reason = reason || '\\x00'::bytea",
        "reason = description",
        "iban = NULL",
        "holder = NULL",
        "iban_index = NULL",
        "document_id = NULL",
        "iban = NULL, holder = NULL, iban_index = NULL",
        "document_id = NULL, iban = NULL, holder = NULL",
    ] {
        let refused = rewrite(a, rejected, statement).await;
        assert!(
            refused.as_deref().is_some_and(|refused| refused.contains(kept)),
            "{statement}: {refused:?}"
        );
    }
    for id in [waiting, approved] {
        let refused = rewrite(
            a,
            id,
            "document_id = NULL, iban = NULL, holder = NULL, iban_index = NULL",
        )
        .await;
        assert!(refused.is_some(), "only a rejected declaratie loses its receipt");
    }

    // The removal clears all four at once and keeps the decision; nothing comes back after it.
    let cleared = rewrite(
        a,
        rejected,
        "document_id = NULL, iban = NULL, holder = NULL, iban_index = NULL",
    )
    .await;
    assert_eq!(cleared, None);
    let removed = last(a).await?;
    assert_eq!(removed.decrypt_reason().await?.as_deref(), Some("Geen bon"));
    for statement in [
        "iban = description",
        "holder = description",
        "iban_index = description",
        "reason = description",
    ] {
        let refused = rewrite(a, rejected, statement).await;
        assert!(
            refused.as_deref().is_some_and(|refused| refused.contains(kept)),
            "{statement} after the removal: {refused:?}"
        );
    }
    Ok(())
}
