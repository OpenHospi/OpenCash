// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::models::retention;
use app::models::{
    AuditAction, AuditRecord, BankAccount, BankLine, Boekjaar, Declaratie, DeclaratieId, DeclaratiePayout,
    DeclaratieStatus, PaymentFile, User, Vereniging, VerenigingId,
};
use laravel::queue;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::bank_import::{Line, by_iban, camt, iban, register, upload};
use super::database::check_now;
use super::declaraties::{account, get, last, post, submit};
use super::documents::session;
use super::roles::Cast;
use super::verenigingen::vereniging;

const UITBETALEN: &str = "/declaraties/uitbetalen";
const FILES: &str = "/declaraties/betaalbestanden";

/// Hands in a declaratie of `cents` to the synthetic IBAN `number` as the member, and approves it.
async fn approved(app: &Application, cast: &Cast, cents: i64, number: u64) -> laravel::Result<DeclaratieId> {
    submit(app, cast.id, &cast.lid, cents, number).await.assert_redirect();
    let declaratie = last(cast.id).await?;
    let cost = account(cast.id, "4010").await?;
    post(
        app,
        cast.id,
        &cast.pen,
        &format!("/declaraties/{}/goedkeuring", declaratie.id),
        json!({ "account": cost, "kind": "aankoop" }),
    )
    .await
    .assert_redirect();
    Ok(declaratie.id)
}

async fn set_payout(app: &Application, a: VerenigingId, user: &User, payout: &str) -> TestResponse {
    app.put("/settings/bankrekeningen/uitbetalen")
        .acting_as(user)
        .with_session(session(a))
        .from("/settings/bankrekeningen")
        .json(json!({ "payout": payout }))
        .await
}

/// Registers the vereniging's bank account with the synthetic IBAN 1 and returns its id.
async fn bank(app: &Application, cast: &Cast) -> laravel::Result<i64> {
    register(app, cast.id, &cast.pen, 1).await.assert_redirect();
    cast.id
        .scope(async || Ok(BankAccount::query().first_or_fail().await?.id.into()))
        .await
}

async fn newest_file(a: VerenigingId) -> laravel::Result<String> {
    a.scope(async || {
        let file = PaymentFile::query()
            .order_by(PaymentFile::id.desc())
            .first_or_fail()
            .await?;
        Ok(format!("{FILES}/{}", file.id))
    })
    .await
}

async fn count(a: VerenigingId, action: AuditAction) -> laravel::Result<u64> {
    a.scope(async || {
        AuditRecord::query()
            .filter(AuditRecord::action.eq(action))
            .count()
            .await
    })
    .await
}

fn order(bank: i64, declaraties: &[DeclaratieId]) -> Value {
    json!({ "bank": bank, "declaraties": declaraties })
}

// NOTE: docs/ARCHITECTURE.md 4.5 "Uitbetalen"; EPC132-08 SCT C2PSP IG 2025 v1.0, 1.5 and 2.95: each
// declaratie is one transfer in euro to the IBAN and holder its submitter gave, and the control sum
// is their total.
#[laravel::test]
async fn the_penningmeester_downloads_one_transfer_per_declaratie(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let first = approved(&app, &cast, 3_495, 7).await?;
    let second = approved(&app, &cast, 1_205, 8).await?;
    let bank = bank(&app, &cast).await?;
    set_payout(&app, a, &cast.pen, "sepa").await.assert_redirect();
    assert_eq!(
        a.scope(async || Vereniging::find_or_fail(a).await)
            .await?
            .declaratie_payout,
        DeclaratiePayout::Sepa
    );
    assert_eq!(count(a, AuditAction::DeclaratiePayoutSet).await?, 1);

    let page = get(&app, a, &cast.pen, UITBETALEN).await;
    page.assert_ok();
    let shown = page
        .assert_inertia()
        .prop("declaraties")
        .cloned()
        .unwrap_or(Value::Null);
    assert_eq!(shown.as_array().map(Vec::len), Some(2));
    assert_eq!(shown[0]["file"], Value::Null);

    post(&app, a, &cast.pen, FILES, order(bank, &[first, second]))
        .await
        .assert_redirect();
    assert_eq!(count(a, AuditAction::PaymentFileMade).await?, 1);
    let file = newest_file(a).await?;
    let download = get(&app, a, &cast.pen, &file).await;
    download.assert_ok();
    let xml = download.text();
    assert!(xml.contains("urn:iso:std:iso:20022:tech:xsd:pain.001.001.09"));
    assert!(xml.contains("<NbOfTxs>2</NbOfTxs><CtrlSum>47.00</CtrlSum>"));
    assert!(
        xml.contains(&format!("<IBAN>{}</IBAN>", iban(1))),
        "paid from the bank account"
    );
    for (id, cents, number) in [(first, "34.95", 7), (second, "12.05", 8)] {
        assert!(xml.contains(&format!("<EndToEndId>OPENCASH-D{id}</EndToEndId>")));
        assert!(xml.contains(&format!("<InstdAmt Ccy=\"EUR\">{cents}</InstdAmt>")));
        assert!(xml.contains(&format!("<IBAN>{}</IBAN>", iban(number))));
    }
    assert!(xml.contains("<Nm>Synthetisch Lid</Nm>"));
    assert!(xml.contains("<BtchBookg>false</BtchBookg>"));
    assert_eq!(count(a, AuditAction::PaymentFileDownloaded).await?, 1);
    get(&app, a, &cast.pen, &file).await.assert_ok();
    assert_eq!(count(a, AuditAction::PaymentFileDownloaded).await?, 2);

    let page = get(&app, a, &cast.pen, UITBETALEN).await;
    let shown = page
        .assert_inertia()
        .prop("declaraties")
        .cloned()
        .unwrap_or(Value::Null);
    assert_eq!(shown[0]["file"]["href"], json!(file));
    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5 "Uitbetalen": a declaratie is in one file until the
// penningmeester releases it, and the release is audited.
#[laravel::test]
async fn a_declaratie_is_in_one_file_until_it_is_released(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let declaratie = approved(&app, &cast, 3_495, 7).await?;
    let bank = bank(&app, &cast).await?;
    set_payout(&app, a, &cast.pen, "sepa").await.assert_redirect();
    post(&app, a, &cast.pen, FILES, order(bank, &[declaratie]))
        .await
        .assert_redirect();
    let first = newest_file(a).await?;

    post(&app, a, &cast.pen, FILES, order(bank, &[declaratie]))
        .await
        .assert_invalid_messages(&[("declaraties", "paymentFileDeclaratie")]);
    assert_eq!(count(a, AuditAction::PaymentFileMade).await?, 1);

    let release = format!("/declaraties/{declaratie}/vrijgave");
    post(&app, a, &cast.pen, &release, json!({})).await.assert_redirect();
    assert_eq!(count(a, AuditAction::PaymentFileReleased).await?, 1);
    post(&app, a, &cast.pen, &release, json!({})).await.assert_not_found();
    get(&app, a, &cast.pen, &first).await.assert_not_found();

    post(&app, a, &cast.pen, FILES, order(bank, &[declaratie]))
        .await
        .assert_redirect();
    assert_ne!(newest_file(a).await?, first);
    get(&app, a, &cast.pen, &newest_file(a).await?).await.assert_ok();
    Ok(())
}

#[laravel::test]
async fn a_file_needs_the_setting_and_approved_declaraties(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let approved = approved(&app, &cast, 3_495, 7).await?;
    submit(&app, a, &cast.lid, 1_000, 8).await.assert_redirect();
    let waiting = last(a).await?.id;
    let bank = bank(&app, &cast).await?;

    post(&app, a, &cast.pen, FILES, order(bank, &[approved]))
        .await
        .assert_invalid_messages(&[("declaraties", "paymentFileByHand")]);
    set_payout(&app, a, &cast.pen, "sepa").await.assert_redirect();
    post(&app, a, &cast.pen, FILES, order(bank, &[approved, waiting]))
        .await
        .assert_invalid_messages(&[("declaraties", "paymentFileDeclaratie")]);
    post(&app, a, &cast.pen, FILES, order(bank, &[]))
        .await
        .assert_invalid_messages(&[("declaraties", "required")]);
    set_payout(&app, a, &cast.pen, "cash").await.assert_invalid(&["payout"]);
    assert_eq!(count(a, AuditAction::PaymentFileMade).await?, 0);
    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5 "Uitbetalen": only the penningmeester sets the payout and pays.
#[laravel::test]
async fn only_the_penningmeester_pays(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let declaratie = approved(&app, &cast, 3_495, 7).await?;
    let bank = bank(&app, &cast).await?;
    set_payout(&app, a, &cast.pen, "sepa").await.assert_redirect();
    post(&app, a, &cast.pen, FILES, order(bank, &[declaratie]))
        .await
        .assert_redirect();
    let file = newest_file(a).await?;

    for other in [&cast.lid, &cast.bestuurslid, &cast.kascommissie, &cast.aspirant] {
        get(&app, a, other, UITBETALEN).await.assert_forbidden();
        get(&app, a, other, &file).await.assert_forbidden();
        post(&app, a, other, FILES, order(bank, &[declaratie]))
            .await
            .assert_forbidden();
        post(
            &app,
            a,
            other,
            &format!("/declaraties/{declaratie}/vrijgave"),
            json!({}),
        )
        .await
        .assert_forbidden();
        set_payout(&app, a, other, "hand").await.assert_forbidden();
    }
    assert_eq!(count(a, AuditAction::PaymentFileDownloaded).await?, 0);
    assert_eq!(count(a, AuditAction::PaymentFileReleased).await?, 0);
    assert_eq!(count(a, AuditAction::DeclaratiePayoutSet).await?, 1);
    Ok(())
}

#[laravel::test]
async fn another_vereniging_reaches_no_file_declaratie_or_bank(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let declaratie = approved(&app, &cast, 3_495, 7).await?;
    let bank_a = bank(&app, &cast).await?;
    set_payout(&app, a, &cast.pen, "sepa").await.assert_redirect();
    post(&app, a, &cast.pen, FILES, order(bank_a, &[declaratie]))
        .await
        .assert_redirect();
    let file = newest_file(a).await?;

    let (b, pen_b) = vereniging(&app, "B").await?;
    set_payout(&app, b, &pen_b, "sepa").await.assert_redirect();
    register(&app, b, &pen_b, 2).await.assert_redirect();
    let bank_b: i64 = b
        .scope(async || Ok(BankAccount::query().first_or_fail().await?.id.into()))
        .await?;
    get(&app, b, &pen_b, &file).await.assert_not_found();
    post(
        &app,
        b,
        &pen_b,
        &format!("/declaraties/{declaratie}/vrijgave"),
        json!({}),
    )
    .await
    .assert_not_found();
    post(&app, b, &pen_b, FILES, order(bank_b, &[declaratie]))
        .await
        .assert_invalid_messages(&[("declaraties", "paymentFileDeclaratie")]);
    post(&app, b, &pen_b, FILES, order(bank_a, &[declaratie]))
        .await
        .assert_invalid_messages(&[("bank", "paymentFileBank")]);
    let page = get(&app, b, &pen_b, UITBETALEN).await;
    assert_eq!(page.assert_inertia().prop("declaraties"), Some(&json!([])));
    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5 "Uitbetalen": "In beide gevallen sluit het bankafschrift de
// declaratie daarna af"; a paid declaratie leaves the file.
#[laravel::test]
async fn the_bank_line_still_closes_a_declaratie_in_a_file(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let declaratie = approved(&app, &cast, 3_495, 7).await?;
    let bank = bank(&app, &cast).await?;
    set_payout(&app, a, &cast.pen, "sepa").await.assert_redirect();
    post(&app, a, &cast.pen, FILES, order(bank, &[declaratie]))
        .await
        .assert_redirect();
    let file = newest_file(a).await?;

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
    let line = a.scope(async || BankLine::query().first_or_fail().await).await?;
    let payable = account(a, "1410").await?;
    post(
        &app,
        a,
        &cast.pen,
        &format!("/te-verwerken/{}/boeking", line.id),
        json!({ "account": payable, "description": "Declaratie", "declaratie": declaratie }),
    )
    .await
    .assert_redirect();
    check_now().await?;
    assert_eq!(last(a).await?.status, DeclaratieStatus::Uitbetaald);
    get(&app, a, &cast.pen, &file).await.assert_not_found();
    post(
        &app,
        a,
        &cast.pen,
        &format!("/declaraties/{declaratie}/vrijgave"),
        json!({}),
    )
    .await
    .assert_not_found();
    let page = get(&app, a, &cast.pen, UITBETALEN).await;
    assert_eq!(page.assert_inertia().prop("declaraties"), Some(&json!([])));
    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.11: a paid declaratie goes with its boekjaar when the retention
// ends, and its payment file with the last of its declaraties.
#[laravel::test]
async fn a_payment_file_goes_with_the_boekjaar_of_its_declaraties(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let declaratie = approved(&app, &cast, 3_495, 7).await?;
    let bank = bank(&app, &cast).await?;
    set_payout(&app, a, &cast.pen, "sepa").await.assert_redirect();
    post(&app, a, &cast.pen, FILES, order(bank, &[declaratie]))
        .await
        .assert_redirect();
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
    let line = a.scope(async || BankLine::query().first_or_fail().await).await?;
    let payable = account(a, "1410").await?;
    post(
        &app,
        a,
        &cast.pen,
        &format!("/te-verwerken/{}/boeking", line.id),
        json!({ "account": payable, "description": "Declaratie", "declaratie": declaratie }),
    )
    .await
    .assert_redirect();
    check_now().await?;
    assert_eq!(last(a).await?.status, DeclaratieStatus::Uitbetaald);

    let ends_on = a.scope(async || Boekjaar::query().first_or_fail().await).await?.ends_on;
    let kept_until = ends_on.checked_add(8.years())?;
    for on in [
        kept_until.checked_sub(3.months())?,
        kept_until.checked_sub(7.days())?,
        kept_until.checked_add(1.day())?,
    ] {
        app.travel_to(on.at(0, 5, 0, 0).in_tz("Europe/Amsterdam")?);
        retention::run().await?;
    }
    a.scope(async || {
        let boekjaar = Boekjaar::query().first_or_fail().await?;
        assert!(boekjaar.erased_on.is_some(), "the boekjaar went: {boekjaar:?}");
        assert!(
            Declaratie::query().first().await?.is_none(),
            "the paid declaratie went with it"
        );
        assert!(PaymentFile::query().first().await?.is_none(), "so did its payment file");
        Ok(())
    })
    .await?;

    Ok(())
}
