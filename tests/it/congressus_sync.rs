// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Reading Congressus sale invoices: the exact amounts, the pages, the refusals, the rate limit,
//! the expired key and the missing financial module, against synthetic answers shaped as the
//! Congressus API v30 document.

use app::config::services::OpenBao;
use app::congressus::CongressusError;
use app::congressus::money::{Euros, EurosError};
use app::models::{
    CongressusInvoice, CongressusKey, CongressusSync, SyncOutcome, Vereniging, VerenigingId, VerenigingStatus,
};
use laravel::http::client::{self, Request};
use laravel::model::update;
use laravel::queue;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::roles::{Cast, as_user};
use crate::verenigingen::vereniging;

const SETTINGS: &str = "/settings/koppelingen/congressus";
const SYNC: &str = "/integrations/congressus/sync";
const INVOICES: &str = "https://api.congressus.nl/v30/sale-invoices";

fn openbao() -> String {
    laravel::config()
        .section::<OpenBao>()
        .address
        .trim_end_matches('/')
        .to_owned()
}

/// Fakes Congressus: the key check, and `invoices` for every page of sale invoices.
pub(crate) fn congressus(invoices: impl Into<client::FakeHandler>) -> client::HttpFake {
    client::fake()
        .allow_stray_requests([format!("{}/*", openbao())])
        .with(
            "api.congressus.nl/v30/vat-categories*",
            json!({ "data": [], "has_next": false }),
        )
        .with("api.congressus.nl/v30/sale-invoices*", invoices)
}

/// A synthetic invoice of 12.1000 incl. 21% btw, with `extra` merged in.
pub(crate) fn invoice(id: i64, extra: Value) -> Value {
    let mut invoice = json!({
        "id": id,
        "invoice_date": "2026-10-01",
        "invoice_status": "open",
        "invoice_number": format!("SYN-{id}"),
        "invoice_type": "contribution",
        "member_id": 7,
        "addressee": "Synthetisch Lid",
        "currency": "EUR",
        "items": [{ "name": "Contributie", "description": null, "quantity": 1, "price": 10.0, "vat_percentage": 21 }],
        "payments": [],
        "price_inclusive_vat": 12.1,
        "price_exclusive_vat": 10.0,
        "vat": 2.1,
        "price_paid": 0,
        "price_unpaid": 12.1,
    });
    if let (Some(invoice), Some(extra)) = (invoice.as_object_mut(), extra.as_object()) {
        invoice.extend(extra.clone());
    }
    invoice
}

pub(crate) fn page(invoices: Vec<Value>, next: Option<u32>) -> Value {
    json!({
        "total": invoices.len(),
        "has_prev": false,
        "prev_num": null,
        "has_next": next.is_some(),
        "next_num": next,
        "data": invoices,
    })
}

/// Saves the API key; the syncs the save queues are faked, so a test starts before the first sync.
pub(crate) async fn with_key(app: &Application, vereniging: VerenigingId, pen: &app::models::User) {
    let _queue = queue::fake();
    as_user(
        app.post("/integrations/congressus")
            .json(json!({ "key": "SyntheticCongressusKey01" })),
        vereniging,
        pen,
    )
    .await
    .assert_redirect_to(SETTINGS);
}

async fn kept(vereniging: VerenigingId) -> laravel::Result<Vec<CongressusInvoice>> {
    vereniging
        .scope(async || {
            CongressusInvoice::query()
                .order_by(CongressusInvoice::congressus_id.asc())
                .get()
                .await
        })
        .await
}

/// Moves the clock to the start of the hour, tomorrow night, that holds `vereniging`'s night slot.
pub(crate) fn at_night_slot(app: &Application, vereniging: VerenigingId) -> laravel::Result<()> {
    let hour = 1 + app::congressus::night_slot(vereniging) / 60;
    let start = app::models::today()?
        .tomorrow()?
        .at(i8::try_from(hour)?, 0, 0, 0)
        .in_tz("Europe/Amsterdam")?;
    app.travel_to(start);

    Ok(())
}

async fn key(vereniging: VerenigingId) -> laravel::Result<CongressusKey> {
    Ok(vereniging
        .scope(async || CongressusKey::of(vereniging).await)
        .await?
        .expect("a key"))
}

// NOTE: Congressus API v30, "Responses": amounts are JSON numbers in euros with up to four
// decimals, read into a decimal type rather than a binary float.
#[test]
fn amounts_are_read_exactly_to_four_decimals() {
    assert_eq!(Euros::parse("12.3456").map(Euros::ten_thousandths), Ok(123_456));
    assert_eq!(Euros::parse("0.1").map(Euros::ten_thousandths), Ok(1_000));
    assert_eq!(Euros::parse("-5").map(Euros::ten_thousandths), Ok(-50_000));
    assert_eq!(Euros::parse("0").map(Euros::ten_thousandths), Ok(0));
    // 2^53 + 1 ten-thousandths: an f64 cannot hold it, so a float would change the amount.
    assert_eq!(
        Euros::parse("900719925474.0993").map(Euros::ten_thousandths),
        Ok(9_007_199_254_740_993)
    );
    assert_eq!(
        Euros::parse("900719925474.0993").map(|euros| euros.to_string()),
        Ok("900719925474.0993".to_owned())
    );
}

#[test]
fn an_amount_written_back_reads_the_same() -> serde_json::Result<()> {
    for literal in ["12.3456", "-0.5", "0", "900719925474.0993"] {
        let amount = Euros::parse(literal).expect("a synthetic amount");
        let written = serde_json::to_string(&amount)?;
        assert_eq!(serde_json::from_str::<Euros>(&written)?, amount, "{written}");
    }
    assert_eq!(serde_json::to_string(&Euros::from_ten_thousandths(-5_000))?, "-0.5000");

    Ok(())
}

#[test]
fn amounts_in_another_form_are_refused() {
    assert_eq!(Euros::parse("12.34567"), Err(EurosError::TooPrecise));
    for literal in [
        "1e2",
        "1.5E1",
        "\"12.00\"",
        "012",
        "1.",
        ".5",
        "null",
        "",
        "-",
        "+1",
        "1,50",
        " 1",
    ] {
        assert_eq!(Euros::parse(literal), Err(EurosError::NotANumber), "{literal}");
    }
    assert_eq!(Euros::parse("99999999999999999999"), Err(EurosError::OutOfRange));
    assert_eq!(Euros::parse("922337203685478"), Err(EurosError::OutOfRange));
}

// NOTE: Congressus API v30, "Pagination" and "Filtering on period": pages of at most 100 through
// `has_next` and `next_num`, over the open boekjaren; `concept` stays out (decided on #58).
#[laravel::test]
async fn the_sync_reads_every_page_once_and_keeps_the_details_encrypted(app: Application) -> laravel::Result<()> {
    let first = page(
        vec![
            invoice(101, json!({})),
            invoice(102, json!({ "invoice_status": "concept" })),
        ],
        Some(2),
    );
    let second = page(
        vec![invoice(
            103,
            json!({ "invoice_status": "paid", "price_paid": 12.1, "price_unpaid": 0 }),
        )],
        None,
    );
    let http = congressus(move |request: &Request| -> client::FakeHandler {
        if request.url().contains("page=2") {
            second.clone().into()
        } else {
            first.clone().into()
        }
    });
    let (a, pen) = vereniging(&app, "A").await?;
    with_key(&app, a, &pen).await;

    CongressusSync::run(a).await?;
    CongressusSync::run(a).await?;

    http.assert_sent(|request: &Request| {
        let url = request.url();
        url.starts_with(INVOICES)
            && url.contains("period_filter=20260901..20270831")
            && url.contains("page_size=100")
            && url.contains("invoice_status=open")
            && url.contains("invoice_status=uncollectible")
            && !url.contains("invoice_status=concept")
            && request.has_header("authorization", "Bearer SyntheticCongressusKey01")
    });
    let rows = kept(a).await?;
    assert_eq!(rows.iter().map(|row| row.congressus_id).collect::<Vec<_>>(), [101, 103]);
    let paid = &rows[1];
    assert_eq!(
        (paid.price_inclusive_vat, paid.price_paid, paid.price_unpaid),
        (121_000, 121_000, 0)
    );
    for row in &rows {
        assert!(
            !row.details.windows(13).any(|part| part == b"Synthetisch L"),
            "the addressee is encrypted"
        );
    }
    let key = key(a).await?;
    assert_eq!(key.sync_outcome, Some(SyncOutcome::Synced));
    assert!(key.synced_at.is_some());
    assert!(key.refused.0.is_empty());

    let page = as_user(app.get(SETTINGS), a, &pen).await;
    let shown = page.assert_inertia().prop("details").cloned().expect("the key");
    assert_eq!(shown["invoices"], 2);
    assert_eq!(shown["syncOutcome"], "synced");
    assert!(
        !page.text().contains("Synthetisch Lid"),
        "no invoice detail reaches the page"
    );

    Ok(())
}

#[laravel::test]
async fn an_invoice_with_a_fifth_decimal_is_refused_and_the_others_are_kept(app: Application) -> laravel::Result<()> {
    let _http = congressus(page(
        vec![
            invoice(201, json!({ "price_unpaid": 12.10001 })),
            invoice(202, json!({ "currency": "USD" })),
            invoice(203, json!({})),
        ],
        None,
    ));
    let (a, pen) = vereniging(&app, "A").await?;
    with_key(&app, a, &pen).await;

    CongressusSync::run(a).await?;

    assert_eq!(
        kept(a).await?.iter().map(|row| row.congressus_id).collect::<Vec<_>>(),
        [203]
    );
    let refused = key(a).await?.refused.0;
    let refused: Vec<(Option<i64>, &str)> = refused.iter().map(|one| (one.id, one.field.as_str())).collect();
    assert_eq!(refused, [(Some(201), "price_unpaid"), (Some(202), "currency")]);

    Ok(())
}

// NOTE: Congressus demo (#1015): an item of a product without a VAT category carries
// `vat_percentage` null; it reads as 0 % only on an invoice whose `vat` is 0.
#[laravel::test]
async fn an_item_without_a_vat_category_reads_as_no_btw_only_on_an_invoice_without_btw(
    app: Application,
) -> laravel::Result<()> {
    let untaxed = json!({
        "items": [{ "name": "Contributie", "description": null, "quantity": 2, "price": 25.5, "vat_percentage": null }],
        "price_inclusive_vat": 51.0,
        "price_exclusive_vat": 51.0,
        "vat": 0,
        "price_unpaid": 51.0,
    });
    let taxed = json!({
        "items": [{ "name": "Contributie", "description": null, "quantity": 1, "price": 10.0, "vat_percentage": null }],
    });
    let _http = congressus(page(vec![invoice(301, untaxed), invoice(302, taxed)], None));
    let (a, pen) = vereniging(&app, "A").await?;
    with_key(&app, a, &pen).await;

    CongressusSync::run(a).await?;

    assert_eq!(
        kept(a).await?.iter().map(|row| row.congressus_id).collect::<Vec<_>>(),
        [301]
    );
    let refused = key(a).await?.refused.0;
    let refused: Vec<(Option<i64>, &str)> = refused.iter().map(|one| (one.id, one.field.as_str())).collect();
    assert_eq!(refused, [(Some(302), "items.vat_percentage")]);

    Ok(())
}

// NOTE: Congressus API v30, "Rate limiting": a 429 carries `Retry-After` in seconds; one without
// it waits a minute, the length of the shorter window.
#[laravel::test]
async fn a_rate_limit_releases_the_job_after_retry_after(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let _http = congressus(json!({}));
        with_key(&app, a, &pen).await;
    }
    for (answer, seconds) in [
        (
            client::response()
                .status(429)
                .header("Retry-After", "30")
                .json(json!({})),
            30,
        ),
        (client::response().status(429).json(json!({})), 60),
    ] {
        let _http = congressus(answer);
        // The gate holds the vereniging's requests back until the last `Retry-After` has passed.
        app.travel(2.minutes());
        let error = CongressusSync::run(a).await.expect_err("a rate limit");
        assert!(matches!(
            error.downcast_ref::<CongressusError>(),
            Some(CongressusError::RateLimited(wait)) if *wait == seconds
        ));
        app.job(CongressusSync { vereniging: a }).await.assert_released();
        assert!(kept(a).await?.is_empty());
        assert_eq!(key(a).await?.sync_outcome, None);
    }

    Ok(())
}

// NOTE: Congressus API v30, "Authentication": past its "Valid until" date a key gets 401 with
// "Your token has expired"; decided on #58: a 403 on the invoices means no financial module.
#[laravel::test]
async fn an_expired_key_or_no_financial_module_is_shown_never_an_empty_list(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let _http = congressus(json!({}));
        with_key(&app, a, &pen).await;
    }
    for (answer, outcome) in [
        (
            client::response()
                .status(401)
                .json(json!({ "message": "Your token has expired" })),
            SyncOutcome::Expired,
        ),
        (
            client::response().status(403).json(json!({ "message": "Forbidden" })),
            SyncOutcome::NoFinancialModule,
        ),
        (
            client::response()
                .status(401)
                .json(json!({ "message": "Unauthorized" })),
            SyncOutcome::Refused,
        ),
    ] {
        let _http = congressus(answer);
        CongressusSync::run(a).await?;
        assert_eq!(key(a).await?.sync_outcome, Some(outcome));
        assert!(key(a).await?.synced_at.is_none());
        let page = as_user(app.get(SETTINGS), a, &pen).await;
        let shown = page.assert_inertia().prop("details").cloned().expect("the key");
        assert_eq!(shown["syncOutcome"], json!(outcome));
    }

    Ok(())
}

#[laravel::test]
async fn an_outage_keeps_what_was_read_and_fails_so_the_job_retries(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let _http = congressus(page(vec![invoice(301, json!({}))], None));
        with_key(&app, a, &pen).await;
        CongressusSync::run(a).await?;
    }
    let synced_at = key(a).await?.synced_at;

    for answer in [
        client::failed_connection(),
        client::response().status(500).json(json!({})).into(),
        "not json".into(),
    ] {
        let _http = congressus(answer);
        assert!(CongressusSync::run(a).await.is_err());
        let key = key(a).await?;
        assert_eq!(key.sync_outcome, Some(SyncOutcome::Unreachable));
        assert_eq!(key.synced_at, synced_at);
    }
    assert_eq!(kept(a).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_starts_a_sync(app: Application) -> laravel::Result<()> {
    let _http = congressus(page(Vec::new(), None));
    let cast = Cast::new(&app, "A").await?;
    let queue = queue::fake();

    as_user(app.post(SYNC), cast.id, &cast.pen).await.assert_not_found();
    with_key(&app, cast.id, &cast.pen).await;
    for actor in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(app.post(SYNC), cast.id, actor).await.assert_forbidden();
    }
    queue.assert_pushed_times::<CongressusSync>(0);

    as_user(app.post(SYNC), cast.id, &cast.pen)
        .await
        .assert_redirect_to(SETTINGS);
    queue.assert_pushed_where::<CongressusSync>(|job| job.vereniging == cast.id);

    Ok(())
}

#[laravel::test]
async fn another_vereniging_never_sees_or_starts_the_sync(app: Application) -> laravel::Result<()> {
    let _http = congressus(page(vec![invoice(401, json!({}))], None));
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    with_key(&app, a, &pen_a).await;
    CongressusSync::run(a).await?;

    let page = as_user(app.get(SETTINGS), b, &pen_b).await;
    assert_eq!(page.assert_inertia().prop("details"), Some(&Value::Null));
    as_user(app.post(SYNC), b, &pen_b).await.assert_not_found();
    assert!(kept(b).await?.is_empty());
    assert_eq!(kept(a).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn the_night_run_queues_only_approved_verenigingen_with_a_key_in_their_slot(
    app: Application,
) -> laravel::Result<()> {
    let _http = congressus(page(Vec::new(), None));
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let (c, _) = vereniging(&app, "C").await?;
    with_key(&app, a, &pen_a).await;
    with_key(&app, b, &pen_b).await;
    b.scope(async || {
        let mut row = Vereniging::find_or_fail(b).await?;
        update!(row {
            status: VerenigingStatus::Suspended
        })
        .await
        .map(drop)
    })
    .await?;
    let queue = queue::fake();
    let slot = app::congressus::night_slot(a);

    // The night of b and c: neither is queued, whichever hour their slot is in.
    for hour in 1..=5 {
        app.travel_to(
            app::models::today()?
                .tomorrow()?
                .at(hour, 0, 0, 0)
                .in_tz("Europe/Amsterdam")?,
        );
        CongressusSync::dispatch_due().await?;
    }

    queue.assert_pushed_times::<CongressusSync>(1);
    queue.assert_not_pushed_where::<CongressusSync>(|job| job.vereniging == b || job.vereniging == c);
    queue.assert_pushed_where::<CongressusSync>(|job| {
        job.vereniging == a && job.queue() == "congressus" && job.delay() == (slot % 60).minutes()
    });

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.11 (#809): a vereniging past its end date reads only, so the daily
// run queues nothing for it.
#[laravel::test]
async fn the_night_run_skips_a_vereniging_past_its_end(app: Application) -> laravel::Result<()> {
    let _http = congressus(page(Vec::new(), None));
    let (a, pen_a) = vereniging(&app, "A").await?;
    with_key(&app, a, &pen_a).await;
    let yesterday = app::models::today()?.yesterday()?;
    a.scope(async || Vereniging::liquidated(a, yesterday, "vereffenaar").await)
        .await?;
    let queue = queue::fake();
    at_night_slot(&app, a)?;

    CongressusSync::dispatch_due().await?;

    queue.assert_pushed_times::<CongressusSync>(0);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.11 ("Inactief"): a dormant vereniging has its koppelingen off.
#[laravel::test]
async fn a_dormant_vereniging_reads_nothing_from_congressus(app: Application) -> laravel::Result<()> {
    let http = congressus(page(vec![invoice(501, json!({}))], None));
    let (a, pen) = vereniging(&app, "A").await?;
    with_key(&app, a, &pen).await;
    a.scope(async || {
        let mut row = Vereniging::find_or_fail(a).await?;
        let role_signed_in_on = app::models::today()?.checked_sub(25.months())?;
        update!(row { role_signed_in_on }).await.map(drop)
    })
    .await?;

    CongressusSync::run(a).await?;

    http.assert_not_sent(|request: &Request| request.url().starts_with(INVOICES));
    assert!(kept(a).await?.is_empty());
    assert_eq!(key(a).await?.sync_outcome, None);

    Ok(())
}

// NOTE: decided on #1054 (owner, 2026-12-19): the first sync and one a week read every invoice;
// the others read the most recently changed first and stop at what they read before.
#[laravel::test]
async fn a_sync_after_the_sweep_reads_only_what_changed(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let _http = congressus(json!({}));
        with_key(&app, a, &pen).await;
    }
    let old = || invoice(801, json!({ "modified": "2026-10-01T10:00:00" }));
    {
        let http = congressus(page(vec![old()], None));
        CongressusSync::run(a).await?;
        http.assert_not_sent(|request: &Request| request.url().contains("order="));
        assert!(key(a).await?.swept_at.is_some());
    }

    app.travel(1.days());
    let changed = page(
        vec![
            invoice(802, json!({ "modified": laravel::now().timestamp().to_string() })),
            old(),
        ],
        Some(2),
    );
    let http = congressus(move |request: &Request| -> client::FakeHandler {
        if request.url().contains("page=2") {
            client::response().status(500).json(json!({})).into()
        } else {
            changed.clone().into()
        }
    });
    CongressusSync::run(a).await?;

    http.assert_sent_count(1);
    http.assert_sent(|request: &Request| request.url().contains("order=modified%3Adesc"));
    assert_eq!(kept(a).await?.len(), 2);
    assert_eq!(key(a).await?.sync_outcome, Some(SyncOutcome::Synced));

    Ok(())
}

#[laravel::test]
async fn an_invoice_whose_modified_did_not_change_is_not_written_again(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let same = page(vec![invoice(811, json!({ "modified": "2026-10-01T10:00:00" }))], None);
    let _http = congressus(same);
    with_key(&app, a, &pen).await;
    CongressusSync::run(a).await?;
    let written = kept(a).await?[0].synced_at;

    app.travel(1.days());
    CongressusSync::run(a).await?;

    assert_eq!(kept(a).await?[0].synced_at, written);

    Ok(())
}

#[laravel::test]
async fn a_week_after_the_sweep_the_sync_reads_every_invoice_again(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let _http = congressus(page(vec![invoice(821, json!({}))], None));
        with_key(&app, a, &pen).await;
        CongressusSync::run(a).await?;
    }

    app.travel(7.days());
    let http = congressus(page(vec![invoice(821, json!({}))], None));
    CongressusSync::run(a).await?;

    http.assert_sent(|request: &Request| request.url().starts_with(INVOICES) && !request.url().contains("order="));

    Ok(())
}
