// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Mollie-saldo account beside Mollie's own balance (#832), against a Mollie the HTTP fake
//! plays with synthetic balances shaped as the Mollie OpenAPI examples: the difference on the
//! Koppelingen page, the warning when a boekjaar closes, and an outage that never reads as zero.

use app::models::{
    Account, AccountId, AuditAction, AuditRecord, Boekjaar, BoekjaarId, BoekjaarState, ClosingReason, JournalEntry,
    MollieConnection, VerenigingId,
};
use laravel::http::client::{self, Request};
use laravel::model::update;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::{Value, json};

use super::year_end::tick_all;
use crate::beginbalans::opening;
use crate::mollie::{GRANTED, connect, mollie, tokens, with_mollie};
use crate::roles::{Cast, as_user};
use crate::verenigingen::vereniging;
use opencash_money::Cents;

const SETTINGS: &str = "/settings/koppelingen/mollie";

fn amount(value: &str) -> Value {
    json!({ "currency": "EUR", "value": value })
}

/// A Mollie that holds `available` and `pending` now, and `closed` at the end of every past day.
fn holding(available: &str, pending: &str, closed: &str) -> client::HttpFake {
    let total =
        |value: &str| json!({ "available": { "amount": amount(value) }, "pending": { "amount": amount("0.00") } });
    mollie(tokens(GRANTED))
        .with(
            "api.mollie.com/v2/balances/primary/report*",
            json!({
                "resource": "balance-report",
                "balanceId": "bal_Synthetic01",
                "timeZone": "Europe/Amsterdam",
                "grouping": "transaction-categories",
                "totals": { "open": total("0.00"), "close": total(closed) },
                "_links": {},
            }),
        )
        .with(
            "api.mollie.com/v2/balances/primary*",
            json!({
                "resource": "balance",
                "id": "bal_Synthetic01",
                "mode": "test",
                "currency": "EUR",
                "status": "active",
                "availableAmount": amount(available),
                "pendingAmount": amount(pending),
                "_links": {},
            }),
        )
}

fn on(app: &Application, year: i16, month: i8, day: i8) -> laravel::Result<()> {
    app.travel_to(date(year, month, day).at(12, 0, 0, 0).in_tz("Europe/Amsterdam")?);
    Ok(())
}

async fn account(vereniging: VerenigingId, number: &str) -> laravel::Result<AccountId> {
    vereniging
        .scope(async || {
            Ok(Account::query()
                .filter(Account::vereniging_id.eq(vereniging) & Account::number.eq(number))
                .first_or_fail()
                .await?
                .id)
        })
        .await
}

/// Connects Mollie for `pen` with the Mollie-saldo on 2010, which the beginbalans opens at € 10.
async fn connected(app: &Application, vereniging: VerenigingId, pen: &app::models::User) -> laravel::Result<()> {
    {
        let _http = mollie(tokens(GRANTED));
        connect(app, vereniging, pen).await;
    }
    vereniging
        .scope(async || JournalEntry::post(pen, "test", opening("2010", "0500").await?).await)
        .await?;
    let saldo = account(vereniging, "2010").await?;
    vereniging
        .scope(async || {
            let mut connection = MollieConnection::of(vereniging).await?.or_abort(404)?;
            update!(connection {
                pull_from: Some(date(2026, 9, 1)),
                account_id: Some(saldo),
                opening_agreed_at: Some(laravel::now().timestamp()),
            })
            .await
            .map(drop)
        })
        .await
}

fn balance(page: &TestResponse) -> Value {
    page.assert_inertia()
        .prop("details")
        .and_then(|mollie| mollie.get("balance"))
        .cloned()
        .unwrap_or_default()
}

async fn first_boekjaar(vereniging: VerenigingId) -> laravel::Result<Boekjaar> {
    vereniging
        .scope(async || {
            Boekjaar::query()
                .filter(Boekjaar::vereniging_id.eq(vereniging))
                .order_by(Boekjaar::starts_on)
                .first_or_fail()
                .await
        })
        .await
}

fn closing(id: BoekjaarId) -> String {
    format!("/settings/boekjaren/{id}/afsluiting")
}

async fn reasons(vereniging: VerenigingId) -> laravel::Result<Vec<ClosingReason>> {
    vereniging.scope(async || ClosingReason::query().get().await).await
}

async fn accepted(vereniging: VerenigingId) -> laravel::Result<u64> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::MollieDifferenceAccepted))
                .count()
                .await
        })
        .await
}

// NOTE: Mollie OpenAPI, operation `get-primary-balance`: `availableAmount` plus `pendingAmount`
// is what Mollie holds now.
#[laravel::test(app = with_mollie)]
async fn the_page_shows_mollies_balance_beside_the_books(app: Application) -> laravel::Result<()> {
    on(&app, 2026, 12, 18)?;
    let cast = Cast::new(&app, "A").await?;
    connected(&app, cast.id, &cast.pen).await?;

    {
        let http = holding("12.00", "3.00", "0.00");
        let page = as_user(app.get(SETTINGS), cast.id, &cast.pen).await;
        assert_eq!(
            balance(&page),
            json!({ "state": "differs", "mollie": 1500, "ledger": 1000, "difference": 500 })
        );
        http.assert_sent(|request: &Request| request.url() == "https://api.mollie.com/v2/balances/primary");
        // The bestuur and the aspirant-penningmeester read the books, so they see it too.
        for reader in [&cast.bestuurslid, &cast.aspirant] {
            let page = as_user(app.get(SETTINGS), cast.id, reader).await;
            assert_eq!(balance(&page)["difference"], json!(500));
        }
        for outsider in [&cast.kascommissie, &cast.lid] {
            as_user(app.get(SETTINGS), cast.id, outsider).await.assert_forbidden();
        }
    }

    let _http = holding("10.00", "0.00", "0.00");
    let page = as_user(app.get(SETTINGS), cast.id, &cast.pen).await;
    assert_eq!(
        balance(&page),
        json!({ "state": "agrees", "mollie": 1000, "ledger": 1000, "difference": 0 })
    );

    Ok(())
}

// NOTE: .claude/rules/reliability.md: an outage shows as such, never as a zero difference.
#[laravel::test(app = with_mollie)]
async fn an_unreachable_mollie_shows_that_never_a_zero(app: Application) -> laravel::Result<()> {
    on(&app, 2026, 12, 18)?;
    let (a, pen) = vereniging(&app, "A").await?;
    connected(&app, a, &pen).await?;
    let _http = mollie(client::failed_connection());

    let page = as_user(app.get(SETTINGS), a, &pen).await;
    assert_eq!(balance(&page), json!({ "state": "unreachable" }));

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn another_vereniging_never_sees_the_balance(app: Application) -> laravel::Result<()> {
    on(&app, 2026, 12, 18)?;
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    connected(&app, a, &pen_a).await?;
    let http = holding("15.00", "0.00", "0.00");

    let page = as_user(app.get(SETTINGS), b, &pen_b).await;
    assert_eq!(page.assert_inertia().prop("details"), Some(&Value::Null));
    http.assert_not_sent(|request: &Request| request.url().contains("/v2/balances"));

    // B, without Mollie, closes its boekjaar without a word about A's difference.
    on(&app, 2027, 9, 15)?;
    let boekjaar = first_boekjaar(b).await?;
    b.scope(async || tick_all(&pen_b, boekjaar.id).await).await?;
    as_user(app.post(closing(boekjaar.id)).json(json!({})), b, &pen_b)
        .await
        .assert_redirect();
    assert_eq!(first_boekjaar(b).await?.state, BoekjaarState::Afgesloten);
    assert!(reasons(b).await?.is_empty());

    Ok(())
}

// NOTE: Mollie OpenAPI, operation `get-balance-report`: the `close` totals of the last day are the
// balance at its end; people decide, OpenCash warns (owner, 2026-12-15).
#[laravel::test(app = with_mollie)]
async fn a_difference_at_the_end_closes_only_with_a_reason(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    on(&app, 2026, 12, 18)?;
    connected(&app, a, &pen).await?;
    on(&app, 2027, 9, 15)?;
    let boekjaar = first_boekjaar(a).await?;
    let http = holding("99.00", "0.00", "9.50");

    as_user(app.post(closing(boekjaar.id)).json(json!({})), a, &pen)
        .await
        .assert_invalid_messages(&[("reason", "mollieDifference|-50")]);
    as_user(app.post(closing(boekjaar.id)).json(json!({ "reason": "  " })), a, &pen)
        .await
        .assert_invalid_messages(&[("reason", "mollieDifference|-50")]);
    assert_eq!(first_boekjaar(a).await?.state, BoekjaarState::Open);
    http.assert_sent(|request: &Request| {
        request.url().contains("balances/primary/report")
            && request.url().contains("from=2027-08-31")
            && request.url().contains("until=2027-09-01")
    });

    as_user(
        app.post(closing(boekjaar.id))
            .json(json!({ "reason": "Synthetisch: een terugbetaling staat in het nieuwe boekjaar" })),
        a,
        &pen,
    )
    .await
    .assert_redirect();
    assert_eq!(first_boekjaar(a).await?.state, BoekjaarState::Afgesloten);
    let kept = reasons(a).await?;
    assert_eq!(kept.len(), 1);
    assert_eq!(
        (
            kept[0].boekjaar_id,
            kept[0].closed_by,
            kept[0].mollie_difference.map(Cents::get)
        ),
        (boekjaar.id, pen.id, Some(-50))
    );
    let plain = b"Synthetisch: een terugbetaling";
    assert!(
        !kept[0].reason.windows(plain.len()).any(|part| part == plain),
        "the reason is encrypted"
    );
    assert_eq!(accepted(a).await?, 1);

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn an_unreachable_mollie_at_the_close_asks_a_reason_too(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    on(&app, 2026, 12, 18)?;
    connected(&app, a, &pen).await?;
    on(&app, 2027, 9, 15)?;
    let boekjaar = first_boekjaar(a).await?;
    let _http = mollie(client::failed_connection());

    as_user(app.post(closing(boekjaar.id)).json(json!({})), a, &pen)
        .await
        .assert_invalid_messages(&[("reason", "mollieUnreachable")]);
    assert_eq!(first_boekjaar(a).await?.state, BoekjaarState::Open);

    as_user(
        app.post(closing(boekjaar.id))
            .json(json!({ "reason": "Synthetisch: storing bij Mollie" })),
        a,
        &pen,
    )
    .await
    .assert_redirect();
    let kept = reasons(a).await?;
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].mollie_difference, None);

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn an_agreeing_balance_closes_without_a_reason(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    on(&app, 2026, 12, 18)?;
    connected(&app, a, &pen).await?;
    on(&app, 2027, 9, 15)?;
    let boekjaar = first_boekjaar(a).await?;
    let _http = holding("99.00", "0.00", "10.00");

    a.scope(async || tick_all(&pen, boekjaar.id).await).await?;
    as_user(app.post(closing(boekjaar.id)).json(json!({})), a, &pen)
        .await
        .assert_redirect();
    assert_eq!(first_boekjaar(a).await?.state, BoekjaarState::Afgesloten);
    assert!(reasons(a).await?.is_empty());
    assert_eq!(accepted(a).await?, 0);

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn only_the_penningmeester_closes_despite_a_difference(app: Application) -> laravel::Result<()> {
    on(&app, 2026, 12, 18)?;
    let cast = Cast::new(&app, "A").await?;
    connected(&app, cast.id, &cast.pen).await?;
    on(&app, 2027, 9, 15)?;
    let boekjaar = first_boekjaar(cast.id).await?;
    let _http = holding("99.00", "0.00", "9.50");

    for actor in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(
            app.post(closing(boekjaar.id)).json(json!({ "reason": "Synthetisch" })),
            cast.id,
            actor,
        )
        .await
        .assert_forbidden();
    }
    assert_eq!(first_boekjaar(cast.id).await?.state, BoekjaarState::Open);
    assert!(reasons(cast.id).await?.is_empty());

    Ok(())
}
