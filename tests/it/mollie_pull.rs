// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The scheduled pull of a vereniging's Mollie balance, against a Mollie the HTTP fake plays with
//! synthetic answers shaped as the Mollie OpenAPI document's examples: every movement stored once,
//! the day a payment was paid, its payment link and recognition key, and a refusal storing nothing.

use app::models::{
    AuditAction, AuditRecord, MollieConnection, MollieTransaction, Vereniging, VerenigingId, VerenigingStatus,
    recognition_key, today,
};
use app::mollie::Amount;
use laravel::http::client::{self, Request};
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::{Value, json};

use crate::mollie::{GRANTED, connect, mollie, tokens, with_mollie};
use crate::verenigingen::vereniging;

const ROTATED: &str = "refresh_SyntheticRotated02";

fn amount(value: &str) -> Value {
    json!({ "currency": "EUR", "value": value })
}

fn movement(id: &str, kind: &str, value: &str, deductions: Option<&str>, at: &str, context: Value) -> Value {
    json!({
        "resource": "balance-transaction",
        "id": id,
        "type": kind,
        "resultAmount": amount(value),
        "initialAmount": amount(value),
        "deductions": deductions.map(amount),
        "createdAt": at,
        "context": context,
    })
}

fn page(key: &str, items: Value, next: Option<&str>) -> Value {
    json!({
        "count": items.as_array().map_or(0, Vec::len),
        "_embedded": { key: items },
        "_links": {
            "self": { "href": "https://api.mollie.com/v2/example", "type": "application/hal+json" },
            "previous": null,
            "next": next.map(|href| json!({ "href": href, "type": "application/hal+json" })),
            "documentation": { "href": "https://docs.mollie.com/", "type": "text/html" },
        },
    })
}

fn payment(id: &str, profile: &str, created: &str, paid: &str) -> Value {
    json!({
        "resource": "payment",
        "id": id,
        "mode": "test",
        "status": "paid",
        "amount": amount("10.00"),
        "description": "Synthetisch",
        "profileId": profile,
        "createdAt": created,
        "paidAt": paid,
        "sequenceType": "oneoff",
        "_links": {},
    })
}

/// A Mollie balance with two ticket payments, one through a payment link, a refund of the first,
/// and an older payment from before the account was connected, over two pages.
pub(crate) fn balance() -> client::HttpFake {
    mollie(json!({
        "access_token": "access_SyntheticAccess02",
        "refresh_token": ROTATED,
        "expires_in": 3600,
        "token_type": "bearer",
        "scope": GRANTED,
    }))
        .with("api.mollie.com/v2/balances/primary/transactions*", |request: &Request| {
            if request.url().contains("from=baltr_Synthetic02") {
                page(
                    "balance_transactions",
                    json!([
                        movement(
                            "baltr_Synthetic02",
                            "payment",
                            "10.00",
                            Some("-0.29"),
                            "2026-12-01T23:31:00+00:00",
                            json!({ "paymentId": "tr_Synthetic01", "paymentDescription": "Ticket 123 Gala" }),
                        ),
                        movement(
                            "baltr_Synthetic01",
                            "payment",
                            "7.50",
                            None,
                            "2026-11-30T12:00:00+00:00",
                            json!({ "paymentId": "tr_Synthetic00", "paymentDescription": "Oud" }),
                        ),
                    ]),
                    None,
                )
            } else {
                page(
                    "balance_transactions",
                    json!([
                        movement(
                            "baltr_Synthetic04",
                            "refund",
                            "-5.00",
                            None,
                            "2026-12-03T10:00:00+00:00",
                            json!({ "paymentId": "tr_Synthetic01", "refundId": "re_Synthetic01", "paymentDescription": "Ticket 123 Gala", "refundDescription": "Terugbetaling gala" }),
                        ),
                        movement(
                            "baltr_Synthetic03",
                            "payment",
                            "10.00",
                            Some("-0.29"),
                            "2026-12-02T09:01:00+00:00",
                            json!({ "paymentId": "tr_Synthetic02", "paymentDescription": "Ticket 124 Gala" }),
                        ),
                    ]),
                    Some("https://api.mollie.com/v2/balances/primary/transactions?from=baltr_Synthetic02&limit=250"),
                )
            }
        })
        .with(
            "api.mollie.com/v2/payments/tr_Synthetic01*",
            // Paid at 00:30 in Amsterdam on 2 December, still 1 December in UTC.
            payment("tr_Synthetic01", "pfl_Synthetic01", "2026-12-01T23:20:00+00:00", "2026-12-01T23:30:00+00:00"),
        )
        .with(
            "api.mollie.com/v2/payments/tr_Synthetic02*",
            payment("tr_Synthetic02", "pfl_Synthetic01", "2026-12-02T08:59:00+00:00", "2026-12-02T09:00:00+00:00"),
        )
        .with(
            "api.mollie.com/v2/payment-links/pl_Synthetic01/payments*",
            page(
                "payments",
                json!([
                    payment("tr_Synthetic02", "pfl_Synthetic01", "2026-12-02T08:59:00+00:00", "2026-12-02T09:00:00+00:00"),
                    payment("tr_SyntheticOld", "pfl_Synthetic01", "2026-11-01T08:59:00+00:00", "2026-11-01T09:00:00+00:00"),
                ]),
                None,
            ),
        )
        .with(
            "api.mollie.com/v2/payment-links*",
            page("payment_links", json!([{ "resource": "payment-link", "id": "pl_Synthetic01" }]), None),
        )
}

/// Connects Mollie for a new vereniging `name`, pulled from 1 December 2026.
pub(crate) async fn connected(app: &Application, name: &str) -> laravel::Result<VerenigingId> {
    let (vereniging, pen) = vereniging(app, name).await?;
    {
        let _http = mollie(tokens(GRANTED));
        connect(app, vereniging, &pen).await;
    }
    vereniging
        .scope(async || {
            let mut connection = MollieConnection::of(vereniging).await?.or_abort(404)?;
            update!(connection {
                pull_from: Some(date(2026, 12, 1))
            })
            .await
            .map(drop)
        })
        .await?;

    Ok(vereniging)
}

pub(crate) async fn stored(vereniging: VerenigingId) -> laravel::Result<Vec<MollieTransaction>> {
    vereniging
        .scope(async || {
            MollieTransaction::query()
                .filter(MollieTransaction::vereniging_id.eq(vereniging))
                .order_by(MollieTransaction::id)
                .get()
                .await
        })
        .await
}

async fn pulls(vereniging: VerenigingId) -> laravel::Result<u64> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::MolliePulled))
                .count()
                .await
        })
        .await
}

// NOTE: Mollie OpenAPI, operation `list-balance-transactions` (newest first, `from` pages back) and
// schema `entity-balance-transaction`: amounts as exact strings, the payment named in `context`.
#[laravel::test(app = with_mollie)]
async fn the_pull_stores_every_new_movement_once(app: Application) -> laravel::Result<()> {
    let a = connected(&app, "A").await?;
    let http = balance();

    MollieTransaction::pull(a).await?;
    MollieTransaction::pull(a).await?;

    // Off production the balance is read in test mode: list-balance-transactions defines
    // `oauth-testmode` (Mollie OpenAPI).
    let reads: Vec<String> = http
        .sent()
        .iter()
        .map(|request| request.url().to_owned())
        .filter(|url| url.contains("/v2/balances/primary/transactions"))
        .collect();
    assert!(!reads.is_empty());
    assert!(reads.iter().all(|url| url.contains("testmode=true")), "{reads:?}");

    let rows = stored(a).await?;
    let ids: Vec<&str> = rows.iter().map(|row| row.mollie_id.as_str()).collect();
    assert_eq!(ids, ["baltr_Synthetic02", "baltr_Synthetic03", "baltr_Synthetic04"]);

    let first = &rows[0];
    assert_eq!(first.kind, "payment");
    assert_eq!((first.cents.get(), first.deduction_cents.get()), (1000, -29));
    assert_eq!(first.occurred_on, date(2026, 12, 2), "paid at 00:30 in Amsterdam");
    assert_eq!(first.payment_link_id, None);
    assert_eq!(first.profile_id.as_deref(), Some("pfl_Synthetic01"));
    let description = a.scope(async || first.decrypt_description().await).await?;
    assert_eq!(description.as_deref(), Some("Ticket 123 Gala"));

    let second = &rows[1];
    assert_eq!(second.payment_link_id.as_deref(), Some("pl_Synthetic01"));
    assert_ne!(first.recognition, second.recognition, "a payment link is its own sale");

    let refund = &rows[2];
    assert_eq!(
        (refund.kind.as_str(), refund.cents.get(), refund.deduction_cents.get()),
        ("refund", -500, 0)
    );
    assert_eq!(refund.payment_id.as_deref(), Some("tr_Synthetic01"));
    assert_eq!(refund.occurred_on, date(2026, 12, 3), "a refund counts on its own day");
    assert_eq!(refund.recognition, None);

    let connection = a.scope(async || MollieConnection::of(a).await).await?.or_abort(404)?;
    assert_eq!(connection.pulled_until.as_deref(), Some("baltr_Synthetic04"));
    assert_eq!(
        a.scope(async || connection.decrypt_refresh_token().await).await?,
        ROTATED
    );
    assert_eq!(pulls(a).await?, 1, "the second pull found nothing new");

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn a_pull_read_again_from_the_start_books_nothing_twice(app: Application) -> laravel::Result<()> {
    let a = connected(&app, "A").await?;
    let _http = balance();
    MollieTransaction::pull(a).await?;
    a.scope(async || {
        let mut connection = MollieConnection::of(a).await?.or_abort(404)?;
        update!(connection { pulled_until: None }).await.map(drop)
    })
    .await?;

    MollieTransaction::pull(a).await?;

    assert_eq!(stored(a).await?.len(), 3);

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn a_refused_pull_stores_nothing(app: Application) -> laravel::Result<()> {
    let a = connected(&app, "A").await?;
    let _http = mollie(tokens(GRANTED)).with(
        "api.mollie.com/v2/balances/primary/transactions*",
        client::response()
            .status(500)
            .json(json!({ "status": 500, "title": "Internal Server Error", "detail": "Synthetic" })),
    );

    assert!(MollieTransaction::pull(a).await.is_err());

    assert!(stored(a).await?.is_empty());
    let connection = a.scope(async || MollieConnection::of(a).await).await?.or_abort(404)?;
    assert_eq!(connection.pulled_until, None);
    assert_eq!(pulls(a).await?, 0);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.11 and verwerkersovereenkomst art. 15 lid 8 (#809): a suspended
// vereniging, and one whose end date or vereffening has passed, reads only, so the pull skips it.
#[laravel::test(app = with_mollie)]
async fn the_pull_skips_a_suspended_vereniging_and_one_past_its_end(app: Application) -> laravel::Result<()> {
    let a = connected(&app, "A").await?;
    let suspended = connected(&app, "B").await?;
    let ended = connected(&app, "C").await?;
    suspended
        .scope(async || {
            let mut row = Vereniging::find_or_fail(suspended).await?;
            update!(row {
                status: VerenigingStatus::Suspended
            })
            .await
            .map(drop)
        })
        .await?;
    let yesterday = today()?.yesterday()?;
    ended
        .scope(async || Vereniging::liquidated(ended, yesterday, "vereffenaar").await)
        .await?;
    let _http = balance();

    MollieTransaction::pull_all().await?;

    assert_eq!(stored(a).await?.len(), 3);
    assert!(stored(suspended).await?.is_empty());
    assert!(stored(ended).await?.is_empty());

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn each_vereniging_sees_only_its_own_movements(app: Application) -> laravel::Result<()> {
    let a = connected(&app, "A").await?;
    let b = connected(&app, "B").await?;
    let (c, _) = vereniging(&app, "C").await?;
    let _http = balance();

    MollieTransaction::pull_all().await?;

    let (rows_a, rows_b) = (stored(a).await?, stored(b).await?);
    assert_eq!((rows_a.len(), rows_b.len()), (3, 3));
    assert!(rows_a.iter().all(|row| row.vereniging_id == a));
    assert_ne!(
        rows_a[0].recognition, rows_b[0].recognition,
        "each vereniging has its own index key"
    );
    assert!(stored(c).await?.is_empty());
    let other = c
        .scope(async || {
            MollieTransaction::query()
                .filter(MollieTransaction::vereniging_id.eq(a))
                .count()
                .await
        })
        .await?;
    assert_eq!(other, 0, "row-level security hides another vereniging's movements");

    Ok(())
}

#[test]
fn the_recognition_key_groups_one_sale() {
    let key = |description| recognition_key(None, "pfl_Synthetic01", description);
    assert_eq!(key("Ticket 123  Gala"), key("ticket 9 gala"));
    assert_eq!(key("Lid 2026-0042"), key("lid 2027-1"));
    assert_ne!(key("Ticket gala"), key("Ticket borrel"));
    assert_ne!(
        key("Ticket gala"),
        recognition_key(None, "pfl_Synthetic02", "Ticket gala")
    );
    assert_eq!(
        recognition_key(Some("pl_Synthetic01"), "pfl_Synthetic01", "Ticket 1"),
        recognition_key(Some("pl_Synthetic01"), "pfl_Synthetic02", "Anders"),
    );
}

// NOTE: Mollie OpenAPI, schema `amount`: an exact decimal string in a currency; OpenCash keeps
// euro cents and refuses what is no euro amount.
#[test]
fn a_mollie_amount_reads_as_exact_cents() {
    let cents = |currency: &str, value: &str| {
        serde_json::from_value::<Amount>(json!({ "currency": currency, "value": value }))
            .expect("an amount")
            .cents()
            .ok()
    };
    assert_eq!(cents("EUR", "10.00"), Some(1000));
    assert_eq!(cents("EUR", "-0.29"), Some(-29));
    assert_eq!(cents("EUR", "10.5"), Some(1050));
    assert_eq!(cents("EUR", "10"), Some(1000));
    assert_eq!(cents("EUR", "0.2900"), Some(29));
    assert_eq!(cents("EUR", "0.2950"), None, "a fraction of a cent");
    assert_eq!(cents("USD", "10.00"), None);
    for value in ["", "-", ".50", "1e3", "10.0a", "+1.00", "1.-5"] {
        assert_eq!(cents("EUR", value), None, "{value}");
    }
}
