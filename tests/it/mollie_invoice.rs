// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Mollie's invoice and the rest of the Mollie balance (#769, #782, #789): the btw deducted in the
//! tijdvak of the invoice, the live pull of settlements and invoices, the payout's bank line, and
//! every kind of movement booked or refused.

use app::models::{
    Account, AuditAction, AuditRecord, BtwPlicht, BtwStatus, Handling, JournalEntry, JournalLine, MollieConnection,
    MollieInvoice, MollieInvoiceId, MollieTransaction, User, VerenigingId,
};
use app::mollie::{Access, Invoice};
use laravel::http::client::{HttpFake, Request};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::{Value, json};

use crate::bank_import::{Line, by_iban, camt, iban, register, upload};
use crate::database::check_now;
use crate::mollie::with_mollie;
use crate::mollie::{GRANTED, mollie};
use crate::mollie_day::{account, started};
use crate::mollie_settlement::{amount, example, stored};
use crate::roles::{Cast, as_user};
use crate::verenigingen::vereniging;

const TE_VERWERKEN: &str = "/te-verwerken";

/// Mollie's invoice of September 2026, issued on 1 October 2026 with 0.55 btw.
fn october() -> Value {
    json!({
        "resource": "invoice",
        "id": "inv_Synthetic10",
        "reference": "2026.10001",
        "vatNumber": null,
        "status": "paid",
        "issuedAt": "2026-10-01",
        "paidAt": "2026-10-01",
        "netAmount": amount("2.60"),
        "vatAmount": amount("0.55"),
        "grossAmount": amount("3.15"),
        "lines": [],
        "_links": {},
    })
}

/// An invoice issued before the pull's start on 1 September 2026.
fn august() -> Value {
    let mut invoice = october();
    invoice["id"] = json!("inv_Synthetic08");
    invoice["reference"] = json!("2026.08001");
    invoice["issuedAt"] = json!("2026-08-01");
    invoice
}

fn movement(id: &str, kind: &str, value: &str, context: Value) -> Value {
    json!({
        "resource": "balance_transaction",
        "id": id,
        "type": kind,
        "resultAmount": amount(value),
        "initialAmount": amount(value),
        "createdAt": "2026-09-16T07:00:00+00:00",
        "context": context,
    })
}

/// Fakes Mollie's balance with `movements`, the example settlement and the invoices.
fn balance(movements: Vec<Value>) -> HttpFake {
    mollie(json!({
        "access_token": "access_SyntheticAccess04",
        "refresh_token": "refresh_SyntheticRotated04",
        "expires_in": 3600,
        "token_type": "bearer",
        "scope": GRANTED,
    }))
    .with(
        "api.mollie.com/v2/balances/primary/transactions*",
        move |_: &Request| {
            json!({
                "count": movements.len(),
                "_embedded": { "balance_transactions": movements.clone() },
                "_links": { "next": null },
            })
        },
    )
    .with("api.mollie.com/v2/settlements/stl_Synthetic01*", example())
    .with(
        "api.mollie.com/v2/invoices*",
        json!({
            "count": 2,
            "_embedded": { "invoices": [october(), august()] },
            "_links": { "next": null },
        }),
    )
}

fn transfer() -> Value {
    movement(
        "baltr_SyntheticOut1",
        "outgoing-transfer",
        "-39.75",
        json!({ "settlementId": "stl_Synthetic01", "transferId": "trf_Synthetic01" }),
    )
}

async fn invoices(vereniging: VerenigingId) -> laravel::Result<Vec<MollieInvoice>> {
    vereniging
        .scope(async || {
            MollieInvoice::query()
                .filter(MollieInvoice::vereniging_id.eq(vereniging))
                .get()
                .await
        })
        .await
}

/// Stores the October invoice and returns its id.
pub(crate) async fn waiting(vereniging: VerenigingId) -> laravel::Result<MollieInvoiceId> {
    let invoice: Invoice = serde_json::from_value(october()).expect("an invoice as Mollie sends it");
    vereniging
        .scope(async || MollieInvoice::store(vereniging, &invoice).await)
        .await?;

    Ok(invoices(vereniging).await?.first().or_abort(500)?.id)
}

pub(crate) async fn plichtig(vereniging: VerenigingId, pen: &User) -> laravel::Result<()> {
    vereniging
        .scope(async || BtwStatus::set(pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await)
        .await
}

async fn deduct(
    app: &Application,
    vereniging: VerenigingId,
    user: &User,
    id: MollieInvoiceId,
    form: Value,
) -> TestResponse {
    as_user(
        app.post(format!("/te-verwerken/mollie-facturen/{id}")).json(form),
        vereniging,
        user,
    )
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

/// The day and the lines of the entry invoice `id` was booked with.
async fn booked(
    vereniging: VerenigingId,
    id: MollieInvoiceId,
) -> laravel::Result<(laravel::time::civil::Date, Vec<(String, i64, Option<String>)>)> {
    vereniging
        .scope(async || {
            let entry = MollieInvoice::find_or_fail(id).await?.journal_entry_id.or_abort(500)?;
            let on = JournalEntry::find_or_fail(entry).await?.booked_on;
            let mut lines = Vec::new();
            for line in JournalLine::query()
                .filter(JournalLine::vereniging_id.eq(vereniging) & JournalLine::journal_entry_id.eq(entry))
                .get()
                .await?
            {
                let number = Account::find_or_fail(line.account_id).await?.number;
                lines.push((number, line.amount.get(), line.btw_code));
            }
            lines.sort();
            Ok((on, lines))
        })
        .await
}

// NOTE: Mollie OpenAPI, schema `settlement-mode`: settlements are always live, so a live access
// reads the settlement behind a transfer and the invoices from the start on, each stored once.
#[laravel::test(app = with_mollie)]
async fn a_live_pull_stores_the_settlement_and_the_invoice_once(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    let http = balance(vec![transfer()]);

    for _ in 0..2 {
        let connection = a.scope(async || MollieConnection::of(a).await).await?.or_abort(500)?;
        let access = Access::in_live_mode("access_SyntheticLive01".to_owned());
        MollieTransaction::pull_through(a, connection, date(2026, 9, 1), &access).await?;
    }

    let settlements = stored(a).await?;
    assert_eq!(settlements.len(), 1);
    assert_eq!(settlements.first().or_abort(500)?.mollie_id, "stl_Synthetic01");
    let invoices = invoices(a).await?;
    assert_eq!(invoices.len(), 1, "the August invoice is from before the start");
    let only = invoices.first().or_abort(500)?;
    assert_eq!(
        (
            only.reference.as_str(),
            only.issued_on,
            only.vat_cents.get(),
            only.gross_cents.get()
        ),
        ("2026.10001", date(2026, 10, 1), 55, 315)
    );
    let sent = http.sent();
    assert!(sent.iter().all(|request| !request.url().contains("testmode")));
    assert!(
        sent.iter()
            .any(|request| request.url().contains("/v2/settlements/stl_Synthetic01"))
    );

    Ok(())
}

// NOTE: Mollie OpenAPI, operation `list-invoices`: invoices bill the live costs, so a test-mode
// pull reads none.
#[laravel::test(app = with_mollie)]
async fn a_test_mode_pull_reads_no_invoice(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    let http = balance(vec![transfer()]);

    MollieTransaction::pull(a).await?;

    assert!(invoices(a).await?.is_empty());
    assert!(!http.sent().iter().any(|request| request.url().contains("/v2/invoices")));

    Ok(())
}

// NOTE: Wet OB 1968 art. 15 lid 1 onder a: the btw "in rekening gebracht" on the invoice is
// deducted in the tijdvak of the invoice; the September settlement booked the costs btw included.
#[laravel::test(app = with_mollie)]
async fn the_invoice_btw_is_voorbelasting_on_the_invoice_date(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    plichtig(a, &pen).await?;
    let id = waiting(a).await?;
    let kosten = account(a, "4610").await?;

    let page = as_user(app.get(TE_VERWERKEN), a, &pen).await;
    let proposed = page
        .assert_inertia()
        .prop("mollieInvoices")
        .cloned()
        .unwrap_or_default();
    assert_eq!(proposed[0]["id"], json!(id));
    assert_eq!(proposed[0]["btw"], json!(55));
    assert_eq!(proposed[0]["account"], json!(kosten));

    deduct(&app, a, &pen, id, json!({ "account": kosten }))
        .await
        .assert_redirect();
    check_now().await?;
    assert_eq!(
        booked(a, id).await?,
        (
            date(2026, 10, 1),
            vec![
                ("1610".to_owned(), 55, Some("5b".to_owned())),
                ("4610".to_owned(), -55, None),
            ]
        )
    );
    assert_eq!(audited(a, AuditAction::MollieInvoiceBooked).await?, 1);

    deduct(&app, a, &pen, id, json!({ "account": kosten }))
        .await
        .assert_invalid_messages(&[("account", "mollieInvoiceBooked")]);
    let page = as_user(app.get(TE_VERWERKEN), a, &pen).await;
    assert_eq!(page.assert_inertia().prop("mollieInvoices"), Some(&json!([])));

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 5.1: a vereniging that cannot deduct the btw keeps it in the costs.
#[laravel::test(app = with_mollie)]
async fn without_btw_plicht_the_invoice_waits_for_nothing(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    let id = waiting(a).await?;
    let kosten = account(a, "4610").await?;

    let page = as_user(app.get(TE_VERWERKEN), a, &pen).await;
    assert_eq!(page.assert_inertia().prop("mollieInvoices"), Some(&json!([])));
    deduct(&app, a, &pen, id, json!({ "account": kosten }))
        .await
        .assert_not_found();
    assert!(invoices(a).await?.iter().all(|invoice| invoice.booked_at.is_none()));

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn only_the_penningmeester_deducts_the_invoice_btw(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    started(&app, a, &cast.pen).await?;
    plichtig(a, &cast.pen).await?;
    let id = waiting(a).await?;
    let kosten = account(a, "4610").await?;

    for user in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        deduct(&app, a, user, id, json!({ "account": kosten }))
            .await
            .assert_forbidden();
    }
    assert!(invoices(a).await?.iter().all(|invoice| invoice.booked_at.is_none()));
    assert_eq!(audited(a, AuditAction::MollieInvoiceBooked).await?, 0);

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn another_vereniging_never_sees_or_books_the_invoice(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    plichtig(a, &pen).await?;
    let id = waiting(a).await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    started(&app, b, &pen_b).await?;
    plichtig(b, &pen_b).await?;
    let kosten_b = account(b, "4610").await?;

    let page = as_user(app.get(TE_VERWERKEN), b, &pen_b).await;
    assert_eq!(page.assert_inertia().prop("mollieInvoices"), Some(&json!([])));
    deduct(&app, b, &pen_b, id, json!({ "account": kosten_b }))
        .await
        .assert_not_found();
    assert!(invoices(a).await?.first().or_abort(500)?.booked_at.is_none());

    Ok(())
}

// NOTE: Mollie OpenAPI, schema `entity-settlement-base`: `reference` is the bank reference "on your
// bank statement", so the transfer's bank line books against the Mollie-saldo.
#[laravel::test(app = with_mollie)]
async fn the_payout_bank_line_is_proposed_on_the_mollie_saldo(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let saldo = started(&app, a, &pen).await?;
    a.scope(async || {
        let settlement = crate::mollie_settlement::settlement(example());
        app::models::MollieSettlement::store(a, &settlement, date(2026, 9, 16)).await
    })
    .await?;
    register(&app, a, &pen, 41).await.assert_redirect();
    upload(
        &app,
        a,
        &pen,
        camt(
            &by_iban(&iban(41)),
            0,
            "2026-09-15",
            "2026-09-17",
            &[
                Line(
                    3_975,
                    "REF-MOL1",
                    "Stichting Mollie Payments",
                    7,
                    "1234567.2609.01 Mollie uitbetaling",
                ),
                Line(3_975, "REF-MOL2", "Synthetisch Lid", 8, "Contributie 2026"),
            ],
            "EUR",
        ),
    )
    .await
    .assert_redirect();

    let page = as_user(app.get(TE_VERWERKEN), a, &pen).await;
    let lines = page.assert_inertia().prop("lines").cloned().unwrap_or_default();
    assert_eq!(lines[0]["proposal"]["account"], json!(saldo));
    assert_eq!(lines[1]["proposal"], Value::Null);

    Ok(())
}

/// The lines of the entry a bank line was booked with, as account number and cents, sorted, and
/// whether the entry keeps a reason.
async fn bank_booked(vereniging: VerenigingId, line: i64) -> laravel::Result<(Vec<(String, i64)>, bool)> {
    vereniging
        .scope(async || {
            let entry = app::models::BankLine::query()
                .filter(app::models::BankLine::id.eq(app::models::BankLineId::from(line)))
                .first_or_fail()
                .await?
                .journal_entry_id
                .or_abort(500)?;
            let reason = JournalEntry::find_or_fail(entry).await?.reason.is_some();
            let mut lines = Vec::new();
            for line in JournalLine::query()
                .filter(JournalLine::vereniging_id.eq(vereniging) & JournalLine::journal_entry_id.eq(entry))
                .get()
                .await?
            {
                lines.push((Account::find_or_fail(line.account_id).await?.number, line.amount.get()));
            }
            lines.sort();
            Ok((lines, reason))
        })
        .await
}

// NOTE: Wet OB 1968 art. 15 lid 1 onder a: the invoice's btw is deducted at its date, so its
// payment by bank is proposed without btw and asks why when it is booked with btw (#806).
#[laravel::test(app = with_mollie)]
async fn a_bank_paid_mollie_invoice_is_proposed_without_btw_and_btw_asks_why(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    plichtig(a, &pen).await?;
    waiting(a).await?;
    let kosten = account(a, "4610").await?;
    register(&app, a, &pen, 41).await.assert_redirect();
    upload(
        &app,
        a,
        &pen,
        camt(
            &by_iban(&iban(41)),
            10_000,
            "2026-10-05",
            "2026-10-05",
            &[
                Line(-315, "REF-INV1", "Mollie B.V.", 7, "Factuur 2026.10001"),
                Line(-315, "REF-INV2", "Mollie B.V.", 7, "Factuur 2026.10001"),
                Line(-315, "REF-OTHER", "Drukkerij", 8, "Factuur 778"),
            ],
            "EUR",
        ),
    )
    .await
    .assert_redirect();

    let page = as_user(app.get(TE_VERWERKEN), a, &pen).await;
    let lines = page.assert_inertia().prop("lines").cloned().unwrap_or_default();
    let ids: Vec<(i64, String)> = lines
        .as_array()
        .or_abort(500)?
        .iter()
        .map(|line| {
            (
                line["id"].as_i64().unwrap_or_default(),
                line["description"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect();
    let paying: Vec<i64> = ids
        .iter()
        .filter(|(_, text)| text.contains("2026.10001"))
        .map(|(id, _)| *id)
        .collect();
    let other = ids.iter().find(|(_, text)| text == "Factuur 778").or_abort(500)?.0;
    for line in lines.as_array().or_abort(500)? {
        if line["description"] == json!("Factuur 778") {
            assert_eq!(line["proposal"], Value::Null);
        } else {
            assert_eq!(line["proposal"]["account"], json!(kosten));
            assert_eq!(line["proposal"]["mollieInvoice"], json!("2026.10001"));
        }
    }
    let book = |line: i64, body: Value| as_user(app.post(format!("/te-verwerken/{line}/boeking")).json(body), a, &pen);

    book(
        paying[0],
        json!({ "account": kosten, "description": "Mollie", "btw": "hoog" }),
    )
    .await
    .assert_invalid_messages(&[("reason", "mollieInvoiceBtw")]);
    book(paying[0], json!({ "account": kosten, "description": "Mollie" }))
        .await
        .assert_redirect();
    book(
        paying[1],
        json!({ "account": kosten, "description": "Mollie", "btw": "hoog", "reason": "Synthetische creditnota" }),
    )
    .await
    .assert_redirect();
    book(
        other,
        json!({ "account": kosten, "description": "Drukwerk", "btw": "hoog" }),
    )
    .await
    .assert_redirect();
    check_now().await?;
    assert_eq!(
        bank_booked(a, paying[0]).await?,
        (vec![("1100".to_owned(), -315), ("4610".to_owned(), 315)], false)
    );
    assert!(bank_booked(a, paying[1]).await?.1, "the override keeps its reason");
    assert!(!bank_booked(a, other).await?.1, "another invoice asks nothing");

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn another_vereniging_pays_nothing_of_the_mollie_invoice(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    plichtig(a, &pen).await?;
    waiting(a).await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    register(&app, b, &pen_b, 42).await.assert_redirect();
    upload(
        &app,
        b,
        &pen_b,
        camt(
            &by_iban(&iban(42)),
            10_000,
            "2026-10-05",
            "2026-10-05",
            &[Line(-315, "REF-INV1", "Mollie B.V.", 7, "Factuur 2026.10001")],
            "EUR",
        ),
    )
    .await
    .assert_redirect();

    let page = as_user(app.get(TE_VERWERKEN), b, &pen_b).await;
    let lines = page.assert_inertia().prop("lines").cloned().unwrap_or_default();
    assert_eq!(lines[0]["proposal"], Value::Null);

    Ok(())
}

// NOTE: Mollie OpenAPI, schemas `balance-transaction-type` and `entity-balance-transaction`: each
// kind is booked by the day proposal, the settlement's costs or the payout's bank line, or refused.
#[test]
fn every_kind_of_movement_is_booked_or_refused() {
    for kind in [
        "payment",
        "refund",
        "returned-refund",
        "chargeback",
        "chargeback-reversal",
        "failed-payment",
        "unauthorized-direct-debit",
    ] {
        assert_eq!(Handling::of(kind), Handling::Day, "{kind}");
    }
    for kind in [
        "payment-fee",
        "failed-payment-fee",
        "reimbursement-fee",
        "balance-charge-fee",
        "bank-charged-failure-fee",
        "fee-prepayment",
        "managed-fee",
        "returned-managed-fee",
        "invoice-compensation",
        "invoice-rounding-compensation",
        "balance-correction",
        "refund-compensation",
        "returned-refund-compensation",
        "chargeback-compensation",
        "reversed-chargeback-compensation",
    ] {
        assert_eq!(Handling::of(kind), Handling::Settlement, "{kind}");
    }
    assert_eq!(Handling::of("outgoing-transfer"), Handling::Payout);
    for kind in [
        "api-payment-rolling-reserve-release",
        "application-fee",
        "balance-reserve",
        "balance-reserve-return",
        "balance-topup",
        "canceled-transfer",
        "canceled-outgoing-transfer",
        "capture",
        "cash-collateral-issuance",
        "cash-collateral-release",
        "failed-platform-split-payment",
        "failed-split-payment-compensation",
        "held-rolling-reserve",
        "incoming-transfer",
        "loan",
        "movement",
        "outgoing-custom-amount-transfer",
        "pending-rolling-reserve",
        "platform-payment-chargeback",
        "platform-payment-refund",
        "post-payment-split-payment",
        "released-rolling-reserve",
        "repayment",
        "returned-platform-payment-refund",
        "returned-transfer",
        "reversed-platform-payment-chargeback",
        "rolling-reserve-hold",
        "rolling-reserve-release",
        "split-payment",
        "split-transaction",
        "to-be-released-rolling-reserve",
        "topup",
        "a-kind-mollie-adds-later",
    ] {
        assert_eq!(Handling::of(kind), Handling::Refused, "{kind}");
    }
}

/// Pulls a top-up, which OpenCash refuses, and a fee, which the settlement carries, and returns
/// the top-up's id.
async fn topped_up(app: &Application, vereniging: VerenigingId, pen: &User) -> laravel::Result<i64> {
    started(app, vereniging, pen).await?;
    let _http = balance(vec![
        movement("baltr_SyntheticTop1", "topup", "50.00", json!({})),
        movement(
            "baltr_SyntheticFee1",
            "payment-fee",
            "-0.29",
            json!({ "paymentId": "tr_Synthetic01", "paymentDescription": "Synthetisch" }),
        ),
    ]);
    MollieTransaction::pull(vereniging).await?;
    let page = as_user(app.get(TE_VERWERKEN), vereniging, pen).await;
    let refused = page.assert_inertia().prop("mollieRefused").cloned().unwrap_or_default();
    assert_eq!(refused.as_array().map(Vec::len), Some(1));
    assert_eq!(refused[0]["kind"], json!("topup"));
    assert_eq!(refused[0]["cents"], json!(5_000));

    refused[0]["id"].as_i64().or_abort(500)
}

async fn handle(app: &Application, vereniging: VerenigingId, user: &User, id: impl std::fmt::Display) -> TestResponse {
    as_user(
        app.post(format!("/te-verwerken/mollie-bewegingen/{id}")),
        vereniging,
        user,
    )
    .await
}

// NOTE: Mollie OpenAPI, schema `entity-balance-transaction`: a top-up is money the vereniging sent
// to Mollie, which no settlement cost or day proposal books; OpenCash refuses it and says so.
#[laravel::test(app = with_mollie)]
async fn a_refused_movement_waits_until_the_penningmeester_handles_it(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let id = topped_up(&app, a, &pen).await?;

    handle(&app, a, &pen, id).await.assert_redirect();
    assert_eq!(audited(a, AuditAction::MollieMovementHandled).await?, 1);
    handle(&app, a, &pen, id)
        .await
        .assert_invalid_messages(&[("movement", "mollieMovementHandled")]);
    let page = as_user(app.get(TE_VERWERKEN), a, &pen).await;
    assert_eq!(page.assert_inertia().prop("mollieRefused"), Some(&json!([])));

    let fee = a
        .scope(async || {
            MollieTransaction::query()
                .filter(MollieTransaction::vereniging_id.eq(a) & MollieTransaction::kind.eq("payment-fee"))
                .first_or_fail()
                .await
        })
        .await?;
    handle(&app, a, &pen, fee.id).await.assert_not_found();

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn only_the_penningmeester_of_the_vereniging_handles_a_refused_movement(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let id = topped_up(&app, a, &cast.pen).await?;
    let (b, pen_b) = vereniging(&app, "B").await?;

    for user in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        handle(&app, a, user, id).await.assert_forbidden();
    }
    handle(&app, b, &pen_b, id).await.assert_not_found();
    let page = as_user(app.get(TE_VERWERKEN), b, &pen_b).await;
    assert_eq!(page.assert_inertia().prop("mollieRefused"), Some(&json!([])));
    assert_eq!(audited(a, AuditAction::MollieMovementHandled).await?, 0);

    Ok(())
}
