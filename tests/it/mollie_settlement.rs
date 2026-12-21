// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The costs of a Mollie settlement (#769): read from the periods at four decimals and rounded
//! once, stored once by the pull, and booked once against the Mollie-saldo by the penningmeester.

use app::models::{
    Account, AuditAction, AuditRecord, BtwPlicht, BtwStatus, JournalLine, MollieSettlement, MollieSettlementId,
    MollieTransaction, SettlementFigures, User, VerenigingId,
};
use app::mollie::Settlement;
use laravel::http::client::{HttpFake, Request};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use opencash_money::Cents;
use serde_json::{Value, json};

use crate::database::check_now;
use crate::mollie::{GRANTED, mollie, with_mollie};
use crate::mollie_day::{account, started};
use crate::roles::{Cast, as_user};
use crate::verenigingen::vereniging;

const TE_VERWERKEN: &str = "/te-verwerken";

pub(crate) fn amount(value: &str) -> Value {
    json!({ "currency": "EUR", "value": value })
}

fn subtotal(net: &str, vat: Option<&str>, gross: &str) -> Value {
    json!({
        "description": "iDEAL",
        "method": "ideal",
        "count": 6,
        "rate": { "fixed": amount("0.3500"), "percentage": null },
        "amountNet": amount(net),
        "amountVat": vat.map(amount),
        "amountGross": amount(gross),
    })
}

/// The settlement of the Mollie OpenAPI example (`get-settlement`): 86.10 of iDEAL less 43.20 of
/// refunds, costs of 2.5410 and 0.6050 with their btw, and 39.75 paid out.
pub(crate) fn example() -> Value {
    json!({
        "resource": "settlement",
        "id": "stl_Synthetic01",
        "reference": "1234567.2609.01",
        "status": "paidout",
        "amount": amount("39.75"),
        "balanceId": "bal_Synthetic01",
        "periods": { "2026": { "09": {
            "revenue": [subtotal("86.1000", None, "86.1000"), subtotal("-43.2000", None, "-43.2000")],
            "costs": [
                subtotal("2.1000", Some("0.4410"), "2.5410"),
                subtotal("0.5000", Some("0.1050"), "0.6050"),
            ],
            "invoiceId": null,
        } } },
        "settledAt": "2026-09-16T09:41:44+00:00",
        "_links": {},
    })
}

pub(crate) fn settlement(value: Value) -> Settlement {
    serde_json::from_value(value).expect("a settlement as Mollie sends it")
}

pub(crate) async fn stored(vereniging: VerenigingId) -> laravel::Result<Vec<MollieSettlement>> {
    vereniging
        .scope(async || {
            MollieSettlement::query()
                .filter(MollieSettlement::vereniging_id.eq(vereniging))
                .get()
                .await
        })
        .await
}

/// Stores the example settlement as paid out on 16 September 2026 and returns its id.
pub(crate) async fn waiting(vereniging: VerenigingId) -> laravel::Result<MollieSettlementId> {
    vereniging
        .scope(async || MollieSettlement::store(vereniging, &settlement(example()), date(2026, 9, 16)).await)
        .await?;

    Ok(stored(vereniging).await?.first().or_abort(500)?.id)
}

/// The lines of the entry settlement `id` was booked with, as account number, cents and btw code.
async fn booked(
    vereniging: VerenigingId,
    id: MollieSettlementId,
) -> laravel::Result<Vec<(String, i64, Option<String>)>> {
    vereniging
        .scope(async || {
            let entry = MollieSettlement::find_or_fail(id)
                .await?
                .journal_entry_id
                .or_abort(500)?;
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
            Ok(lines)
        })
        .await
}

fn line(number: &str, cents: i64, btw: Option<&str>) -> (String, i64, Option<String>) {
    (number.to_owned(), cents, btw.map(str::to_owned))
}

async fn confirm(
    app: &Application,
    vereniging: VerenigingId,
    user: &User,
    id: MollieSettlementId,
    form: Value,
) -> TestResponse {
    as_user(
        app.post(format!("/te-verwerken/mollie-uitbetalingen/{id}")).json(form),
        vereniging,
        user,
    )
    .await
}

async fn audited(vereniging: VerenigingId) -> laravel::Result<u64> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::MollieSettlementBooked))
                .count()
                .await
        })
        .await
}

// NOTE: docs/ARCHITECTURE.md 5.1 "Afronden en aftrekbare btw": a half cent goes away from zero.
#[test]
fn ten_thousandths_round_half_a_cent_away_from_zero() {
    assert_eq!(Cents::from_ten_thousandths(31_460).get(), 315);
    assert_eq!(Cents::from_ten_thousandths(31_449).get(), 314);
    assert_eq!(Cents::from_ten_thousandths(31_450).get(), 315);
    assert_eq!(Cents::from_ten_thousandths(-31_450).get(), -315);
    assert_eq!(Cents::from_ten_thousandths(-31_449).get(), -314);
    assert_eq!(Cents::from_ten_thousandths(0).get(), 0);
}

// NOTE: Mollie OpenAPI, `get-settlement` example: 86.10 - 43.20 revenue and 39.75 paid out; each
// period's revenue is rounded once and the costs are what Mollie withheld.
#[test]
fn a_settlement_sums_each_period_at_four_decimals_and_rounds_once() {
    assert_eq!(
        SettlementFigures::of(&settlement(example())).expect("readable figures"),
        SettlementFigures {
            amount: 3_975,
            revenue: 4_290,
            costs: 315,
        }
    );

    let mut two_months = example();
    two_months["periods"]["2026"]["10"] = json!({
        "revenue": [subtotal("10.0050", None, "10.0050")],
        "costs": [subtotal("0.2900", Some("0.0609"), "0.3509")],
    });
    two_months["amount"] = amount("49.40");
    assert_eq!(
        SettlementFigures::of(&settlement(two_months)).expect("readable figures"),
        SettlementFigures {
            amount: 4_940,
            revenue: 5_291,
            costs: 351,
        }
    );

    let mut odd = example();
    odd["periods"]["2026"]["09"]["revenue"][0]["amountGross"] = amount("86.10005");
    assert!(SettlementFigures::of(&settlement(odd)).is_err());
}

/// Fakes a balance that sent the example settlement to the bank on 16 September 2026.
fn transferred() -> HttpFake {
    let transfer = json!({
        "resource": "balance_transaction",
        "id": "baltr_SyntheticOut1",
        "type": "outgoing-transfer",
        "resultAmount": amount("-39.75"),
        "initialAmount": amount("-39.75"),
        "createdAt": "2026-09-16T07:00:00+00:00",
        "context": { "settlementId": "stl_Synthetic01", "transferId": "trf_Synthetic01" },
    });
    mollie(json!({
        "access_token": "access_SyntheticAccess03",
        "refresh_token": "refresh_SyntheticRotated03",
        "expires_in": 3600,
        "token_type": "bearer",
        "scope": GRANTED,
    }))
    .with(
        "api.mollie.com/v2/balances/primary/transactions*",
        move |_: &Request| {
            json!({
                "count": 1,
                "_embedded": { "balance_transactions": [transfer.clone()] },
                "_links": { "next": null },
            })
        },
    )
    .with("api.mollie.com/v2/settlements/stl_Synthetic01*", example())
}

// NOTE: Mollie OpenAPI, schema `settlement-mode`: settlements are always live, so a test-mode
// pull stores the transfer and asks Mollie for no settlement.
#[laravel::test(app = with_mollie)]
async fn a_test_mode_pull_asks_for_no_settlement(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    let http = transferred();

    MollieTransaction::pull(a).await?;

    assert!(stored(a).await?.is_empty());
    assert!(
        !http
            .sent()
            .iter()
            .any(|request| request.url().contains("/v2/settlements/"))
    );

    Ok(())
}

// NOTE: Mollie OpenAPI, schema `entity-settlement-base`: a settlement id is unique, so a
// settlement read again on a later pull keeps its one row.
#[laravel::test(app = with_mollie)]
async fn a_settlement_is_stored_once(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    waiting(a).await?;
    waiting(a).await?;

    let settlements = stored(a).await?;
    assert_eq!(settlements.len(), 1);
    let only = settlements.first().or_abort(500)?;
    assert_eq!(only.mollie_id, "stl_Synthetic01");
    assert_eq!(only.settled_on, date(2026, 9, 16));
    assert_eq!((only.amount_cents.get(), only.costs_cents.get()), (3_975, 315));
    assert_eq!(only.reference.as_deref(), Some("1234567.2609.01"));
    assert!(only.booked_at.is_none());

    Ok(())
}

// NOTE: Wet OB 1968 art. 15 lid 1 onder a ties the deduction to Mollie's invoice, so a btw-plichtige
// vereniging books the settlement's costs btw included; docs/ARCHITECTURE.md 5.1.
#[laravel::test(app = with_mollie)]
async fn the_costs_book_once_against_the_mollie_saldo_btw_included(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    a.scope(async || BtwStatus::set(&pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await)
        .await?;
    let id = waiting(a).await?;
    let kosten = account(a, "4610").await?;

    let page = as_user(app.get(TE_VERWERKEN), a, &pen).await;
    let proposed = page.assert_inertia().prop("settlements").cloned().unwrap_or_default();
    assert_eq!(proposed[0]["id"], json!(id));
    assert_eq!(proposed[0]["costs"], json!(315));
    assert_eq!(proposed[0]["account"], json!(kosten));

    confirm(&app, a, &pen, id, json!({ "account": kosten }))
        .await
        .assert_redirect();
    check_now().await?;
    assert_eq!(
        booked(a, id).await?,
        [line("2010", -315, None), line("4610", 315, None)]
    );
    assert_eq!(audited(a).await?, 1);

    confirm(&app, a, &pen, id, json!({ "account": kosten }))
        .await
        .assert_invalid_messages(&[("account", "mollieSettlementBooked")]);
    let page = as_user(app.get(TE_VERWERKEN), a, &pen).await;
    assert_eq!(page.assert_inertia().prop("settlements"), Some(&json!([])));

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 5.1: a vereniging that cannot deduct the btw books it with the costs.
#[laravel::test(app = with_mollie)]
async fn without_btw_plicht_the_costs_book_gross(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    let id = waiting(a).await?;
    let kosten = account(a, "4610").await?;
    let saldo = account(a, "2010").await?;

    confirm(&app, a, &pen, id, json!({ "account": saldo }))
        .await
        .assert_invalid_messages(&[("account", "mollieSaldoCoding")]);
    confirm(&app, a, &pen, id, json!({ "account": kosten }))
        .await
        .assert_redirect();
    check_now().await?;
    assert_eq!(
        booked(a, id).await?,
        [line("2010", -315, None), line("4610", 315, None)]
    );

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn only_the_penningmeester_books_a_settlement(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    started(&app, a, &cast.pen).await?;
    let id = waiting(a).await?;
    let kosten = account(a, "4610").await?;

    for user in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        confirm(&app, a, user, id, json!({ "account": kosten }))
            .await
            .assert_forbidden();
    }
    assert!(stored(a).await?.iter().all(|settlement| settlement.booked_at.is_none()));
    assert_eq!(audited(a).await?, 0);

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn another_vereniging_never_sees_or_books_the_settlement(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    let id = waiting(a).await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    started(&app, b, &pen_b).await?;
    let kosten_b = account(b, "4610").await?;

    let page = as_user(app.get(TE_VERWERKEN), b, &pen_b).await;
    assert_eq!(page.assert_inertia().prop("settlements"), Some(&json!([])));
    confirm(&app, b, &pen_b, id, json!({ "account": kosten_b }))
        .await
        .assert_not_found();
    assert!(stored(a).await?.first().or_abort(500)?.booked_at.is_none());

    Ok(())
}
