// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::models::retention;
use app::models::{
    AuditAction, AuditRecord, BankAccount, BankLine, Boekjaar, Declaratie, DeclaratieId, DeclaratieStatus, PaymentFile,
    User, VerenigingId,
};
use laravel::queue;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::bank_import::{Line, by_iban, camt, iban, number, upload};
use super::database::check_now;
use super::declaraties::{account, get, last, post, submit};
use super::documents::session;
use super::roles::Cast;
use super::verenigingen::vereniging;

const UITBETALEN: &str = "/declaraties/uitbetalen";
const FILES: &str = "/declaraties/betaalbestanden";

/// Hands in a declaratie of `cents` to the synthetic IBAN `number` as the member, and approves it.
pub(crate) async fn approved(app: &Application, cast: &Cast, cents: i64, number: u64) -> laravel::Result<DeclaratieId> {
    submit(app, cast.id, &cast.lid, cents, number).await.assert_redirect();
    let declaratie = last(cast.id).await?;
    let cost = account(cast.id, "4010").await?;
    post(
        app,
        cast.id,
        &cast.pen,
        &format!("/declaraties/{}/goedkeuring", declaratie.id),
        json!({ "account": cost, "kind": "aankoop", "kostenplaats": super::declaraties::algemeen(cast.id).await? }),
    )
    .await
    .assert_redirect();
    Ok(declaratie.id)
}

/// A synthetic Dutch IBAN at the bank with `code`. An account number below ten fails the
/// elfproef, so no real account has it.
pub(crate) fn at_bank(code: &str, number: u64) -> String {
    let bban = format!("{code}{number:010}");
    let digits: String = format!("{bban}NL00")
        .chars()
        .filter_map(|c| c.to_digit(36))
        .map(|digit| digit.to_string())
        .collect();
    let remainder = digits
        .chars()
        .filter_map(|c| c.to_digit(10))
        .fold(0_u32, |rest, digit| (rest * 10 + digit) % 97);
    format!("NL{:02}{bban}", 98 - remainder)
}

/// Registers the vereniging's bank account with the IBAN `account` on ledger account 1100 Bank and
/// returns its id.
pub(crate) async fn bank(app: &Application, a: VerenigingId, pen: &User, account: &str) -> laravel::Result<i64> {
    bank_on(app, a, pen, "1100", account).await
}

/// Registers a bank account with the IBAN `account` on the ledger account `ledger`.
async fn bank_on(app: &Application, a: VerenigingId, pen: &User, ledger: &str, account: &str) -> laravel::Result<i64> {
    let ledger = number(a, ledger).await?;
    app.post("/settings/bankrekeningen")
        .acting_as(pen)
        .with_session(session(a))
        .json(json!({ "account": ledger, "iban": account, "own": true }))
        .await
        .assert_redirect();
    a.scope(async || {
        let newest = BankAccount::query()
            .order_by(BankAccount::id.desc())
            .first_or_fail()
            .await?;
        Ok(newest.id.into())
    })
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
    let debtor = at_bank("ABNA", 1);
    let bank = bank(&app, a, &cast.pen, &debtor).await?;

    let page = get(&app, a, &cast.pen, UITBETALEN).await;
    page.assert_ok();
    let props = page.assert_inertia();
    let shown = props.prop("declaraties").cloned().unwrap_or(Value::Null);
    assert_eq!(shown.as_array().map(Vec::len), Some(2));
    assert_eq!(shown[0]["file"], Value::Null);
    assert_eq!(
        props
            .prop("banks")
            .and_then(|banks| banks.get(0))
            .map(|bank| &bank["file"]),
        Some(&json!(true))
    );
    assert_eq!(props.prop("canPay"), Some(&json!(true)));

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
    assert!(xml.contains("<ReqdExctnDt><Dt>"));
    assert!(
        xml.contains(&format!("<IBAN>{debtor}</IBAN>")),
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
    let bank = bank(&app, a, &cast.pen, &at_bank("INGB", 1)).await?;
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

// NOTE: Rabobank Generic Payment File 1.9.3, 1 and 1.1: Rabobank Internetbankieren (Professional)
// takes pain.001.001.03, whose RequestedExecutionDate is a plain date.
#[laravel::test]
async fn a_rabobank_account_gets_the_version_rabobank_describes(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let declaratie = approved(&app, &cast, 3_495, 7).await?;
    let bank = bank(&app, a, &cast.pen, &at_bank("RABO", 1)).await?;
    post(&app, a, &cast.pen, FILES, order(bank, &[declaratie]))
        .await
        .assert_redirect();
    let download = get(&app, a, &cast.pen, &newest_file(a).await?).await;
    download.assert_ok();
    let xml = download.text();
    assert!(xml.contains("urn:iso:std:iso:20022:tech:xsd:pain.001.001.03"));
    assert!(!xml.contains("<ReqdExctnDt><Dt>"));
    assert!(xml.contains(&format!("<EndToEndId>OPENCASH-D{declaratie}</EndToEndId>")));
    Ok(())
}

// NOTE: decision on #131 (2026-12-18): a bank without a published pain.001 description gets no
// file; its declaraties are paid by hand.
#[laravel::test]
async fn a_bank_without_a_description_gets_no_file(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let declaratie = approved(&app, &cast, 3_495, 7).await?;
    let unknown = bank(&app, a, &cast.pen, &iban(1)).await?;
    let triodos = bank_on(&app, a, &cast.pen, "1110", &at_bank("TRIO", 2)).await?;

    let page = get(&app, a, &cast.pen, UITBETALEN).await;
    let banks = page.assert_inertia().prop("banks").cloned().unwrap_or(Value::Null);
    let files: Option<Vec<&Value>> = banks
        .as_array()
        .map(|banks| banks.iter().map(|bank| &bank["file"]).collect());
    assert_eq!(files, Some(vec![&json!(false), &json!(false)]));
    for no_file in [unknown, triodos] {
        post(&app, a, &cast.pen, FILES, order(no_file, &[declaratie]))
            .await
            .assert_invalid_messages(&[("bank", "paymentFileNoProfile")]);
    }
    assert_eq!(count(a, AuditAction::PaymentFileMade).await?, 0);
    Ok(())
}

#[laravel::test]
async fn a_file_holds_only_approved_declaraties(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let approved = approved(&app, &cast, 3_495, 7).await?;
    submit(&app, a, &cast.lid, 1_000, 8).await.assert_redirect();
    let waiting = last(a).await?.id;
    let bank = bank(&app, a, &cast.pen, &at_bank("SNSB", 3)).await?;
    post(&app, a, &cast.pen, FILES, order(bank, &[approved, waiting]))
        .await
        .assert_invalid_messages(&[("declaraties", "paymentFileDeclaratie")]);
    post(&app, a, &cast.pen, FILES, order(bank, &[]))
        .await
        .assert_invalid_messages(&[("declaraties", "required")]);
    assert_eq!(count(a, AuditAction::PaymentFileMade).await?, 0);
    Ok(())
}

// NOTE: decision on #131 (2026-12-18): the bestuur, the aspirant-penningmeester and the kascommissie
// read payment files as they read the ledger (BW 2:9, BW 2:48 lid 2); only the penningmeester makes
// a file or releases a declaratie; a member without a role reads none.
#[laravel::test]
async fn every_role_reads_the_files_and_only_the_penningmeester_pays(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let declaratie = approved(&app, &cast, 3_495, 7).await?;
    let bank = bank(&app, a, &cast.pen, &at_bank("ABNA", 1)).await?;
    post(&app, a, &cast.pen, FILES, order(bank, &[declaratie]))
        .await
        .assert_redirect();
    let file = newest_file(a).await?;
    let release = format!("/declaraties/{declaratie}/vrijgave");

    get(&app, a, &cast.lid, UITBETALEN).await.assert_forbidden();
    get(&app, a, &cast.lid, &file).await.assert_forbidden();
    let mut downloads = 0;
    for reader in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant] {
        let page = get(&app, a, reader, UITBETALEN).await;
        page.assert_ok();
        let props = page.assert_inertia();
        assert_eq!(props.prop("canPay"), Some(&json!(false)));
        let shown = props.prop("declaraties").cloned().unwrap_or(Value::Null);
        assert_eq!(shown[0]["file"]["href"], json!(file));
        get(&app, a, reader, &file).await.assert_ok();
        downloads += 1;
    }
    for other in [&cast.lid, &cast.bestuurslid, &cast.kascommissie, &cast.aspirant] {
        post(&app, a, other, FILES, order(bank, &[declaratie]))
            .await
            .assert_forbidden();
        post(&app, a, other, &release, json!({})).await.assert_forbidden();
    }
    assert_eq!(count(a, AuditAction::PaymentFileDownloaded).await?, downloads);
    assert_eq!(count(a, AuditAction::PaymentFileMade).await?, 1);
    assert_eq!(count(a, AuditAction::PaymentFileReleased).await?, 0);
    Ok(())
}

#[laravel::test]
async fn another_vereniging_reaches_no_file_declaratie_or_bank(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let declaratie = approved(&app, &cast, 3_495, 7).await?;
    let bank_a = bank(&app, a, &cast.pen, &at_bank("ABNA", 1)).await?;
    post(&app, a, &cast.pen, FILES, order(bank_a, &[declaratie]))
        .await
        .assert_redirect();
    let file = newest_file(a).await?;

    let (b, pen_b) = vereniging(&app, "B").await?;
    let bank_b = bank(&app, b, &pen_b, &at_bank("ABNA", 2)).await?;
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
    let props = page.assert_inertia();
    assert_eq!(props.prop("declaraties"), Some(&json!([])));
    assert_eq!(
        props.prop("banks").and_then(Value::as_array).map(Vec::len),
        Some(1),
        "only its own account"
    );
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
    let debtor = at_bank("ABNA", 1);
    let bank = bank(&app, a, &cast.pen, &debtor).await?;
    post(&app, a, &cast.pen, FILES, order(bank, &[declaratie]))
        .await
        .assert_redirect();
    let file = newest_file(a).await?;

    upload(
        &app,
        a,
        &cast.pen,
        camt(
            &by_iban(&debtor),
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
    let debtor = at_bank("ABNA", 1);
    let bank = bank(&app, a, &cast.pen, &debtor).await?;
    post(&app, a, &cast.pen, FILES, order(bank, &[declaratie]))
        .await
        .assert_redirect();
    upload(
        &app,
        a,
        &cast.pen,
        camt(
            &by_iban(&debtor),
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
