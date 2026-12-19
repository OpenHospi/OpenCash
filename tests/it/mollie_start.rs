// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The start of the Mollie pull and the opening of the Mollie-saldo (#705), against a Mollie the
//! HTTP fake plays with a synthetic balance report shaped as the Mollie OpenAPI example.

use app::models::{
    Account, AccountId, AuditAction, AuditRecord, JournalEntry, JournalLine, MollieConnection, VerenigingId,
};
use laravel::http::client::{self, Request};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::{Value, json};

use crate::beginbalans::opening;
use crate::mollie::{GRANTED, connect, mollie, tokens, with_mollie};
use crate::roles::{Cast, as_user};
use crate::verenigingen::vereniging;

const SETTINGS: &str = "/settings/koppelingen";
const START: &str = "/integrations/mollie/start";
const OPENING: &str = "/integrations/mollie/opening";

fn amount(value: &str) -> Value {
    json!({ "amount": { "currency": "EUR", "value": value } })
}

/// A Mollie whose primary balance held 12.34 available and 5.00 pending at the start.
fn balance() -> client::HttpFake {
    mollie(tokens(GRANTED)).with(
        "api.mollie.com/v2/balances/primary/report*",
        json!({
            "resource": "balance-report",
            "balanceId": "bal_Synthetic01",
            "timeZone": "Europe/Amsterdam",
            "from": "2026-09-01",
            "until": "2026-09-02",
            "grouping": "transaction-categories",
            "totals": {
                "open": { "available": amount("12.34"), "pending": amount("5.00") },
                "close": { "available": amount("12.34"), "pending": amount("5.00") },
            },
            "_links": {},
        }),
    )
}

/// Pins today to 18 December 2026, inside the first boekjaar of 1 September.
fn on_18_december(app: &Application) -> laravel::Result<()> {
    app.travel_to(date(2026, 12, 18).at(12, 0, 0, 0).in_tz("Europe/Amsterdam")?);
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

async fn connection(vereniging: VerenigingId) -> laravel::Result<MollieConnection> {
    vereniging
        .scope(async || MollieConnection::of(vereniging).await?.or_abort(404))
        .await
}

async fn actions(vereniging: VerenigingId, action: AuditAction) -> laravel::Result<u64> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(action))
                .count()
                .await
        })
        .await
}

async fn lines(vereniging: VerenigingId, entry: app::models::JournalEntryId) -> laravel::Result<Vec<(AccountId, i64)>> {
    vereniging
        .scope(async || {
            let lines = JournalLine::query()
                .filter(JournalLine::vereniging_id.eq(vereniging) & JournalLine::journal_entry_id.eq(entry))
                .order_by(JournalLine::id)
                .get()
                .await?;
            Ok(lines.into_iter().map(|line| (line.account_id, line.amount)).collect())
        })
        .await
}

fn setup(page: &TestResponse) -> Value {
    page.assert_inertia().prop("setup").cloned().unwrap_or_default()
}

// NOTE: decision of 2026-12-18 on #61: the start defaults to the current boekjaar's first day,
// and OpenCash proposes Mollie's balance of the day before from the balance report.
#[laravel::test(app = with_mollie)]
async fn the_penningmeester_chooses_the_start_and_books_the_opening_once(app: Application) -> laravel::Result<()> {
    on_18_december(&app)?;
    let http = balance();
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let saldo = account(a, "2010").await?;
    let reserve = account(a, "0500").await?;

    let page = setup(&as_user(app.get(SETTINGS), a, &pen).await);
    assert_eq!(page["proposedStart"], json!("2026-09-01"));
    assert!(
        page["saldoAccounts"]
            .as_array()
            .is_some_and(|accounts| accounts.iter().any(|item| item["value"] == json!(saldo.to_string())))
    );

    as_user(
        app.post(START).json(json!({ "on": "2026-09-01", "account": saldo })),
        a,
        &pen,
    )
    .await
    .assert_redirect_to(SETTINGS);
    let chosen = connection(a).await?;
    assert_eq!(
        (chosen.pull_from, chosen.account_id),
        (Some(date(2026, 9, 1)), Some(saldo))
    );
    assert_eq!(chosen.start_reason, None);
    assert_eq!(actions(a, AuditAction::MollieStartChosen).await?, 1);

    let page = setup(&as_user(app.get(SETTINGS), a, &pen).await);
    assert_eq!(
        page["opening"],
        json!({ "state": "proposed", "on": "2026-09-01", "mollie": 1734, "ledger": 0, "difference": 1734 })
    );
    http.assert_sent(|request: &Request| {
        request.url().contains("balances/primary/report")
            && request.url().contains("from=2026-09-01")
            && request.url().contains("until=2026-09-02")
    });

    as_user(app.post(OPENING).json(json!({ "account": reserve })), a, &pen)
        .await
        .assert_redirect_to(SETTINGS);
    let posted = connection(a).await?.opening_entry_id.or_abort(500)?;
    let entry = a.scope(async || JournalEntry::find_or_fail(posted).await).await?;
    assert_eq!(entry.booked_on, date(2026, 9, 1));
    assert_eq!(lines(a, posted).await?, [(saldo, 1734), (reserve, -1734)]);
    assert_eq!(actions(a, AuditAction::MollieOpeningPosted).await?, 1);

    as_user(app.post(OPENING).json(json!({ "account": reserve })), a, &pen)
        .await
        .assert_invalid_messages(&[("account", "mollieOpeningPosted")]);
    assert_eq!(setup(&as_user(app.get(SETTINGS), a, &pen).await), json!({}));

    Ok(())
}

// NOTE: BW 2:10 lid 1: the beginbalans holds the Mollie-saldo already, so only the difference is
// booked and nothing counts twice.
#[laravel::test(app = with_mollie)]
async fn the_opening_books_only_the_difference_with_the_books(app: Application) -> laravel::Result<()> {
    on_18_december(&app)?;
    let _http = balance();
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    a.scope(async || JournalEntry::post(&pen, "test", opening("2010", "0500").await?).await)
        .await?;
    let saldo = account(a, "2010").await?;
    let reserve = account(a, "0500").await?;
    as_user(
        app.post(START).json(json!({ "on": "2026-09-01", "account": saldo })),
        a,
        &pen,
    )
    .await
    .assert_redirect_to(SETTINGS);

    let page = setup(&as_user(app.get(SETTINGS), a, &pen).await);
    assert_eq!(page["opening"]["ledger"], json!(1000));
    assert_eq!(page["opening"]["difference"], json!(734));

    as_user(app.post(OPENING).json(json!({ "account": reserve })), a, &pen)
        .await
        .assert_redirect_to(SETTINGS);
    let posted = connection(a).await?.opening_entry_id.or_abort(500)?;
    assert_eq!(lines(a, posted).await?, [(saldo, 734), (reserve, -734)]);

    Ok(())
}

// NOTE: Mollie OpenAPI, `get-balance-report`: the balance at the start does not change, so an
// opening that agrees is settled once and Mollie is not asked again (#736).
#[laravel::test(app = with_mollie)]
async fn balances_that_agree_book_nothing_and_settle_the_opening(app: Application) -> laravel::Result<()> {
    on_18_december(&app)?;
    let http = mollie(tokens(GRANTED)).with(
        "api.mollie.com/v2/balances/primary/report*",
        json!({ "totals": {
            "open": { "available": amount("10.00"), "pending": amount("0.00") },
            "close": { "available": amount("10.00"), "pending": amount("0.00") },
        } }),
    );
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    a.scope(async || JournalEntry::post(&pen, "test", opening("2010", "0500").await?).await)
        .await?;
    let saldo = account(a, "2010").await?;
    let reserve = account(a, "0500").await?;
    as_user(
        app.post(START).json(json!({ "on": "2026-09-01", "account": saldo })),
        a,
        &pen,
    )
    .await
    .assert_redirect_to(SETTINGS);

    let page = setup(&as_user(app.get(SETTINGS), a, &pen).await);
    assert_eq!(page["opening"]["state"], json!("agrees"));
    let settled = connection(a).await?;
    assert!(settled.opening_agreed_at.is_some());
    assert_eq!(actions(a, AuditAction::MollieOpeningAgreed).await?, 1);
    as_user(app.post(OPENING).json(json!({ "account": reserve })), a, &pen)
        .await
        .assert_invalid_messages(&[("account", "mollieOpeningNone")]);
    assert_eq!(connection(a).await?.opening_entry_id, None);

    let reports = |http: &client::HttpFake| {
        http.sent()
            .iter()
            .filter(|request| request.url().contains("balances/primary/report"))
            .count()
    };
    let asked = reports(&http);
    assert_eq!(setup(&as_user(app.get(SETTINGS), a, &pen).await), json!({}));
    assert_eq!(reports(&http), asked, "a settled opening asks Mollie nothing");
    assert_eq!(actions(a, AuditAction::MollieOpeningAgreed).await?, 1);

    Ok(())
}

// NOTE: decision of 2026-12-18 on #61: a later start counts payments before it outside OpenCash or
// twice, so OpenCash warns and the penningmeester keeps it with a reason.
#[laravel::test(app = with_mollie)]
async fn a_later_start_is_kept_only_with_a_reason(app: Application) -> laravel::Result<()> {
    on_18_december(&app)?;
    let _http = balance();
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let saldo = account(a, "2010").await?;

    for reason in [None, Some("   ")] {
        as_user(
            app.post(START)
                .json(json!({ "on": "2026-10-01", "account": saldo, "reason": reason })),
            a,
            &pen,
        )
        .await
        .assert_invalid_messages(&[("reason", "mollieStartReason")]);
    }
    assert_eq!(connection(a).await?.pull_from, None);

    as_user(
        app.post(START)
            .json(json!({ "on": "2026-10-01", "account": saldo, "reason": "Mollie tot oktober met de hand geboekt" })),
        a,
        &pen,
    )
    .await
    .assert_redirect_to(SETTINGS);
    let chosen = connection(a).await?;
    assert_eq!(chosen.pull_from, Some(date(2026, 10, 1)));
    let sealed = chosen.start_reason.or_abort(500)?;
    assert!(
        !String::from_utf8_lossy(&sealed).contains("met de hand"),
        "the reason is encrypted"
    );

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn a_start_outside_the_books_or_on_another_account_is_refused(app: Application) -> laravel::Result<()> {
    on_18_december(&app)?;
    let _http = balance();
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let saldo = account(a, "2010").await?;
    let bank = account(a, "1100").await?;

    let refused = [
        (
            json!({ "on": "2026-12-19", "account": saldo }),
            "on",
            "mollieStartFuture",
        ),
        (
            json!({ "on": "2026-08-31", "account": saldo }),
            "on",
            "mollieStartBeforeOpenCash",
        ),
        (
            json!({ "on": "2026-09-01", "account": bank }),
            "account",
            "mollieLedger",
        ),
    ];
    for (body, field, message) in refused {
        as_user(app.post(START).json(body), a, &pen)
            .await
            .assert_invalid_messages(&[(field, message)]);
    }
    as_user(app.post(OPENING).json(json!({ "account": saldo })), a, &pen)
        .await
        .assert_not_found();

    as_user(
        app.post(START).json(json!({ "on": "2026-09-01", "account": saldo })),
        a,
        &pen,
    )
    .await
    .assert_redirect_to(SETTINGS);
    as_user(
        app.post(START)
            .json(json!({ "on": "2026-09-02", "account": saldo, "reason": "Opnieuw" })),
        a,
        &pen,
    )
    .await
    .assert_invalid_messages(&[("on", "mollieStartChosen")]);
    as_user(app.post(OPENING).json(json!({ "account": saldo })), a, &pen)
        .await
        .assert_invalid_messages(&[("account", "mollieOpeningAccount")]);
    assert_eq!(connection(a).await?.pull_from, Some(date(2026, 9, 1)));

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn only_the_penningmeester_chooses_the_start_or_books_the_opening(app: Application) -> laravel::Result<()> {
    on_18_december(&app)?;
    let http = balance();
    let cast = Cast::new(&app, "A").await?;
    connect(&app, cast.id, &cast.pen).await;
    let saldo = account(cast.id, "2010").await?;
    let reserve = account(cast.id, "0500").await?;

    for actor in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(
            app.post(START).json(json!({ "on": "2026-09-01", "account": saldo })),
            cast.id,
            actor,
        )
        .await
        .assert_forbidden();
    }
    as_user(
        app.post(START).json(json!({ "on": "2026-09-01", "account": saldo })),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect_to(SETTINGS);
    for actor in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(app.post(OPENING).json(json!({ "account": reserve })), cast.id, actor)
            .await
            .assert_forbidden();
    }
    for reader in [&cast.bestuurslid, &cast.aspirant] {
        let page = as_user(app.get(SETTINGS), cast.id, reader).await;
        assert_eq!(setup(&page), json!({}), "no balance for a role that cannot book it");
    }
    http.assert_not_sent(|request: &Request| request.url().contains("balances/primary/report"));
    assert_eq!(connection(cast.id).await?.opening_entry_id, None);

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn another_vereniging_never_reaches_the_start_or_the_opening(app: Application) -> laravel::Result<()> {
    on_18_december(&app)?;
    let _http = balance();
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    connect(&app, a, &pen_a).await;
    let saldo_a = account(a, "2010").await?;
    let saldo_b = account(b, "2010").await?;

    as_user(
        app.post(START).json(json!({ "on": "2026-09-01", "account": saldo_b })),
        b,
        &pen_b,
    )
    .await
    .assert_not_found();
    connect(&app, b, &pen_b).await;
    as_user(
        app.post(START).json(json!({ "on": "2026-09-01", "account": saldo_a })),
        b,
        &pen_b,
    )
    .await
    .assert_invalid_messages(&[("account", "mollieLedger")]);
    as_user(app.post(OPENING).json(json!({ "account": saldo_a })), b, &pen_b)
        .await
        .assert_not_found();
    assert_eq!(connection(a).await?.pull_from, None);

    Ok(())
}

// NOTE: reliability: an outage shows as such, never as a zero balance.
#[laravel::test(app = with_mollie)]
async fn an_unreachable_mollie_shows_no_opening(app: Application) -> laravel::Result<()> {
    on_18_december(&app)?;
    let _http = mollie(tokens(GRANTED)).with(
        "api.mollie.com/v2/balances/primary/report*",
        client::response().status(503),
    );
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let saldo = account(a, "2010").await?;
    let reserve = account(a, "0500").await?;
    as_user(
        app.post(START).json(json!({ "on": "2026-09-01", "account": saldo })),
        a,
        &pen,
    )
    .await
    .assert_redirect_to(SETTINGS);

    let page = setup(&as_user(app.get(SETTINGS), a, &pen).await);
    assert_eq!(page["opening"], json!({ "state": "unreachable" }));
    as_user(app.post(OPENING).json(json!({ "account": reserve })), a, &pen)
        .await
        .assert_status(502);
    assert_eq!(connection(a).await?.opening_entry_id, None);

    Ok(())
}
