// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The gate every Congressus request passes: one request at a time per vereniging, paced, slower
//! when the window runs low, and a sync that resumes from the page an outage stopped it at.

use std::time::{Duration, Instant};

use app::congressus::{self, Congressus, CongressusError};
use app::models::{CongressusSync, SyncOutcome};
use laravel::cache;
use laravel::http::client::{self, Request};
use laravel::task;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::congressus_sync::{congressus, invoice, page, with_key};
use crate::verenigingen::vereniging;

const CHECK: &str = "api.congressus.nl/v30/vat-categories*";

fn api(vereniging: i64) -> Congressus {
    Congressus::new(app::models::VerenigingId::from(vereniging), "synthetic-key".to_owned())
}

// NOTE: Congressus API v30, "Rate limiting": the headers let a client slow down before the limit;
// spread evenly over the window, the requests left last until it resets.
#[test]
fn the_gap_spreads_the_requests_left_once_the_window_runs_low() {
    let quarter = Duration::from_millis(250);
    assert_eq!(congressus::gap(None, None, None, 0), quarter);
    assert_eq!(congressus::gap(Some("300"), Some("360"), Some("60"), 0), quarter);
    assert_eq!(congressus::gap(Some("72"), Some("360"), Some("60"), 0), quarter);
    assert_eq!(
        congressus::gap(Some("71"), Some("360"), Some("71"), 0),
        Duration::from_secs(1)
    );
    assert_eq!(
        congressus::gap(Some("10"), Some("10000"), Some("600"), 0),
        Duration::from_secs(60)
    );
    assert_eq!(
        congressus::gap(Some("0"), Some("360"), Some("5"), 0),
        Duration::from_secs(5)
    );
    assert_eq!(congressus::gap(Some("many"), Some("360"), None, 0), quarter);
}

#[test]
fn a_wait_gets_up_to_half_a_minute_of_jitter_and_an_outage_backs_off() {
    for _ in 0..200 {
        assert!(congressus::jitter() <= 30);
    }
    for (attempt, least) in [(1, 60), (2, 120), (3, 240), (5, 960), (9, 960)] {
        let wait = congressus::backoff(attempt);
        assert!((least..=least + 30).contains(&wait), "attempt {attempt}: {wait}");
    }
}

#[laravel::test]
async fn requests_of_one_vereniging_are_at_least_a_quarter_second_apart(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with(CHECK, json!({ "data": [], "has_next": false }));
    let one = api(1);
    let started = Instant::now();
    for _ in 0..3 {
        one.check().await?;
    }

    assert!(
        started.elapsed() >= Duration::from_millis(500),
        "{:?}",
        started.elapsed()
    );
    http.assert_sent_count(3);

    Ok(())
}

#[laravel::test]
async fn another_vereniging_does_not_wait_for_the_first(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(CHECK, json!({ "data": [], "has_next": false }));
    api(11).check().await?;
    let started = Instant::now();
    api(12).check().await?;

    assert!(
        started.elapsed() < Duration::from_millis(250),
        "{:?}",
        started.elapsed()
    );

    Ok(())
}

#[laravel::test]
async fn a_request_waits_while_another_of_the_same_vereniging_runs(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with(CHECK, json!({ "data": [], "has_next": false }));
    let held = cache::lock("congressus:gate:21", 1.minutes())?;
    assert!(held.acquire().await?);
    let waiting = task::spawn(async { api(21).check().await });
    task::sleep(Duration::from_millis(600)).await;
    http.assert_sent_count(0);

    held.release().await?;
    waiting.await??;
    http.assert_sent_count(1);

    Ok(())
}

// NOTE: Congressus API v30, "Rate limiting": a 429 says how long the administration waits; every
// job of the vereniging waits as long, instead of sending its own request into the limit.
#[laravel::test]
async fn after_a_rate_limit_the_vereniging_sends_nothing_until_retry_after(app: Application) -> laravel::Result<()> {
    {
        let _http = client::fake().with(
            CHECK,
            client::response()
                .status(429)
                .header("Retry-After", "45")
                .json(json!({})),
        );
        assert!(matches!(api(31).check().await, Err(CongressusError::RateLimited(45))));
    }
    let http = client::fake().with(CHECK, json!({ "data": [], "has_next": false }));
    assert!(matches!(api(31).check().await, Err(CongressusError::RateLimited(_))));
    http.assert_sent_count(0);

    app.travel(1.minutes());
    api(31).check().await?;
    http.assert_sent_count(1);

    Ok(())
}

// NOTE: Congressus API v30, "Pagination": `has_next` and `next_num`; an outage halfway resumes at
// the page it stopped at, so the pages read before are not asked again.
#[laravel::test]
async fn a_sync_after_an_outage_resumes_from_the_stored_page(app: Application) -> laravel::Result<()> {
    let first = page(vec![invoice(601, json!({}))], Some(2));
    let second = page(vec![invoice(602, json!({}))], None);
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let _http = congressus(json!({}));
        with_key(&app, a, &pen).await;
    }
    {
        let first = first.clone();
        let _http = congressus(move |request: &Request| -> client::FakeHandler {
            if request.url().contains("page=2") {
                client::response().status(503).json(json!({})).into()
            } else {
                first.clone().into()
            }
        });
        assert!(CongressusSync::run(a).await.is_err());
    }
    let http = congressus(move |request: &Request| -> client::FakeHandler {
        if request.url().contains("page=2") {
            second.clone().into()
        } else {
            first.clone().into()
        }
    });
    CongressusSync::run(a).await?;

    http.assert_sent_count(1);
    http.assert_sent(|request: &Request| request.url().contains("page=2"));
    let key = a
        .scope(async || app::models::CongressusKey::of(a).await)
        .await?
        .expect("a key");
    assert_eq!(key.sync_outcome, Some(SyncOutcome::Synced));

    Ok(())
}

#[laravel::test]
async fn an_outage_releases_the_job_to_try_again_later(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let _http = congressus(json!({}));
        with_key(&app, a, &pen).await;
    }
    let _http = congressus(client::response().status(502).json(json!({})));

    app.job(CongressusSync { vereniging: a }).await.assert_released();

    Ok(())
}

#[laravel::test]
async fn a_list_longer_than_the_cap_is_an_outcome_never_a_silent_cut(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let _http = congressus(json!({}));
        with_key(&app, a, &pen).await;
    }
    cache::put(&format!("congressus:sync:{a}:page"), congressus::MAX_PAGES, 1.hours()).await?;
    let _http = congressus(page(vec![invoice(701, json!({}))], Some(congressus::MAX_PAGES + 1)));

    CongressusSync::run(a).await?;

    let key = a
        .scope(async || app::models::CongressusKey::of(a).await)
        .await?
        .expect("a key");
    assert_eq!(key.sync_outcome, Some(SyncOutcome::TooLong));

    Ok(())
}

// NOTE: decided on #1054 (owner, 2026-12-19): the daily reads spread over 01:00 to 06:00 Europe/
// Amsterdam by a hash of the vereniging id.
#[test]
fn the_night_slots_spread_the_verenigingen_over_five_hours() {
    let mut per_hour = [0_u32; 5];
    for id in 1..=1_000 {
        let slot = congressus::night_slot(app::models::VerenigingId::from(id));
        assert!((0..300).contains(&slot), "{slot}");
        assert_eq!(slot, congressus::night_slot(app::models::VerenigingId::from(id)));
        per_hour[usize::try_from(slot / 60).expect("an hour")] += 1;
    }

    assert!(per_hour.iter().all(|count| (150..=250).contains(count)), "{per_hour:?}");
}

#[laravel::test]
async fn a_vereniging_is_due_only_in_the_hour_of_its_slot(app: Application) -> laravel::Result<()> {
    let vereniging = app::models::VerenigingId::from(42);
    let slot = congressus::night_slot(vereniging);
    let night = app::models::today()?.tomorrow()?;
    for hour in 0..=7 {
        app.travel_to(night.at(hour, 0, 0, 0).in_tz("Europe/Amsterdam")?);
        let expected = (i64::from(hour) == 1 + slot / 60).then_some(slot % 60);
        assert_eq!(congressus::due_within_the_hour(vereniging)?, expected, "{hour}:00");
    }

    Ok(())
}
