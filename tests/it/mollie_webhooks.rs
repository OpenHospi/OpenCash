// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Mollie webhook subscription of a connection and the signed calls that start its pull
//! sooner, against a Mollie the HTTP fake plays with synthetic answers shaped as the Mollie
//! OpenAPI document's examples. A call is only a signal: forged, repeated or another vereniging's
//! calls queue nothing for the wrong vereniging and book nothing twice.

use app::models::{MollieConnection, MolliePull, Vereniging, VerenigingId, VerenigingStatus};
use laravel::http::Method;
use laravel::http::client::{self, Request};
use laravel::model::update;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::json;

use crate::mollie::{GRANTED, connect, mollie, tokens, with_mollie};
use crate::mollie_pull::{balance, stored};
use crate::roles::as_user;
use crate::verenigingen::vereniging;

const BODY: &str = r#"{"resource":"event","id":"event_Synthetic01","type":"payment.paid","entityId":"tr_Synthetic01","createdAt":"2026-12-02T09:00:00.0Z"}"#;

/// The synthetic signing secret the fake hands out for the webhook `url`, one per connection.
fn secret_for(url: &str) -> String {
    format!("SyntheticSecret{}", url.rsplit('/').next().unwrap_or_default())
}

/// Mollie's webhooks API: one earlier subscription to `stale`, and a creation that echoes the URL
/// with its own secret.
fn webhooks(stale: &str) -> client::HttpFake {
    let stale = stale.to_owned();
    mollie(tokens(GRANTED)).with("api.mollie.com/v2/webhooks*", move |request: &Request| {
        let hook = |id: &str, url: &str| {
            json!({
                "resource": "webhook", "id": id, "url": url, "profileId": "pfl_Synthetic01",
                "createdAt": "2026-12-01T10:00:00+00:00", "name": "OpenCash", "status": "enabled",
                "mode": "test", "eventTypes": ["payment.paid"], "_links": {},
            })
        };
        if request.method() == Method::DELETE {
            client::response().status(204)
        } else if request.method() == Method::POST {
            let data = request.data();
            let url = data["url"].as_str().unwrap_or_default();
            let mut created = hook("hook_SyntheticNew", url);
            created["webhookSecret"] = json!(secret_for(url));
            client::response().status(201).json(created)
        } else {
            client::response().json(json!({
                "count": 2,
                "_embedded": { "webhooks": [hook("hook_SyntheticStale", &stale), hook("hook_SyntheticOther", "https://elders.example.org/hook")] },
                "_links": { "self": { "href": "https://api.mollie.com/v2/webhooks", "type": "application/hal+json" }, "next": null },
            }))
        }
    })
}

fn signature(secret: &str, body: &str) -> String {
    let key = aws_lc_rs::hmac::Key::new(aws_lc_rs::hmac::HMAC_SHA256, secret.as_bytes());
    let tag = aws_lc_rs::hmac::sign(&key, body.as_bytes());
    let hex: String = tag.as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
    format!("sha256={hex}")
}

async fn connection(vereniging: VerenigingId) -> laravel::Result<MollieConnection> {
    vereniging
        .scope(async || MollieConnection::of(vereniging).await?.or_abort(404))
        .await
}

fn path(connection: i64) -> String {
    format!("/api/webhooks/mollie/{connection}")
}

/// Connects Mollie for a new vereniging `name` with a webhook subscription, pulled from
/// 1 December 2026, and returns it with its connection's id.
async fn subscribed(app: &Application, name: &str) -> laravel::Result<(VerenigingId, i64)> {
    let (vereniging, pen) = vereniging(app, name).await?;
    {
        let _http = webhooks("https://elders.example.org/old");
        connect(app, vereniging, &pen).await;
    }
    let id = vereniging
        .scope(async || {
            let mut connection = MollieConnection::of(vereniging).await?.or_abort(404)?;
            let id = connection.id;
            update!(connection {
                pull_from: Some(date(2026, 12, 1))
            })
            .await?;
            Ok(id)
        })
        .await?;

    Ok((vereniging, id))
}

async fn call(app: &Application, connection: i64, signature: Option<&str>, body: &str) -> TestResponse {
    let request = app
        .post(path(connection))
        .header("content-type", "application/json")
        .body(body.to_owned());
    match signature {
        Some(signature) => request.header("x-mollie-signature", signature).await,
        None => request.await,
    }
}

// NOTE: Mollie OpenAPI, operations `list-webhooks`, `delete-webhook` and `create-webhook`; Mollie
// docs `reference/webhooks-new.md`, "Limits": a subscription left on this URL goes first.
#[laravel::test(app = with_mollie)]
async fn connecting_subscribes_to_the_payment_and_balance_events(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let _http = webhooks("https://elders.example.org/old");
        connect(&app, a, &pen).await;
    }
    let first = connection(a).await?;
    let mine = laravel::url::route(app::http::handlers::mollie_webhooks::store, first.id)?;
    // Connecting again finds the first subscription on the same URL, and replaces it.
    let http = webhooks(&mine);

    connect(&app, a, &pen).await;

    let stored = connection(a).await?;
    assert_eq!(stored.id, first.id);
    assert_eq!(stored.webhook_id.as_deref(), Some("hook_SyntheticNew"));
    let sealed = stored.webhook_secret.clone().expect("a sealed secret");
    http.assert_sent(|request: &Request| {
        request.method() == Method::POST && request.data()["url"].as_str() == Some(mine.as_str())
    });
    assert!(mine.ends_with(&path(stored.id)), "{mine}");
    let secret = secret_for(&mine);
    assert!(
        !sealed.windows(secret.len()).any(|part| part == secret.as_bytes()),
        "the secret stays encrypted"
    );
    http.assert_sent(|request: &Request| {
        request.method() == Method::POST
            && request.url().contains("/v2/webhooks")
            && request.data()["eventTypes"] == json!(["payment.paid", "balance-transaction.created"])
            && request.data()["testmode"] == json!(true)
    });
    http.assert_sent(|request: &Request| {
        request.method() == Method::DELETE && request.url().contains("/v2/webhooks/hook_SyntheticStale")
    });
    http.assert_not_sent(|request: &Request| request.url().contains("hook_SyntheticOther"));

    Ok(())
}

// A webhook only starts the pull sooner, so a subscription Mollie refuses keeps the connection.
#[laravel::test(app = with_mollie)]
async fn a_refused_subscription_still_connects(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let _http = mollie(tokens(GRANTED)).with(
        "api.mollie.com/v2/webhooks*",
        client::response()
            .status(422)
            .json(json!({ "status": 422, "title": "Unprocessable Entity", "detail": "Invalid URL provided" })),
    );

    connect(&app, a, &pen).await;

    let stored = connection(a).await?;
    assert_eq!((stored.webhook_id, stored.webhook_secret), (None, None));

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn disconnecting_removes_the_subscription_before_revoking(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let _http = webhooks("https://elders.example.org/old");
        connect(&app, a, &pen).await;
    }
    let http = webhooks("https://elders.example.org/old");

    as_user(app.delete("/integrations/mollie"), a, &pen)
        .await
        .assert_redirect();

    http.assert_sent(|request: &Request| {
        request.method() == Method::DELETE && request.url().contains("/v2/webhooks/hook_SyntheticNew")
    });
    http.assert_sent(|request: &Request| {
        request.method() == Method::DELETE && request.url() == "https://api.mollie.com/oauth2/tokens"
    });
    assert!(a.scope(async || MollieConnection::of(a).await).await?.is_none());

    Ok(())
}

// NOTE: Mollie docs `reference/webhooks-new.md`, "Manual signature verification": the call is
// checked against the connection's own secret; it only queues that vereniging's pull.
#[laravel::test(app = with_mollie)]
async fn a_signed_call_queues_only_its_own_verenigings_pull(app: Application) -> laravel::Result<()> {
    let (a, id_a) = subscribed(&app, "A").await?;
    let (b, _) = subscribed(&app, "B").await?;
    let secret_a = secret_for(&path(id_a));
    let queue = queue::fake();

    call(&app, id_a, Some(&signature(&secret_a, BODY)), BODY)
        .await
        .assert_ok();
    // A rotation sends the old and the new signature; one that matches is enough. The test
    // client keeps one value per header, so the rule is checked directly.
    let valid = signature(&secret_a, BODY);
    assert!(app::mollie::signed(
        secret_a.as_bytes(),
        BODY.as_bytes(),
        ["sha256=00", valid.as_str()]
    ));
    assert!(!app::mollie::signed(
        secret_a.as_bytes(),
        BODY.as_bytes(),
        ["sha256=00", "md5=00"]
    ));
    assert!(!app::mollie::signed(
        secret_a.as_bytes(),
        BODY.as_bytes(),
        [valid.trim_start_matches("sha256=")]
    ));

    queue.assert_pushed_where::<MolliePull>(|job| job.job().vereniging == a);
    queue.assert_not_pushed_where::<MolliePull>(|job| job.job().vereniging == b);

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn a_forged_or_misdirected_call_queues_nothing(app: Application) -> laravel::Result<()> {
    let (_a, id_a) = subscribed(&app, "A").await?;
    let (_b, id_b) = subscribed(&app, "B").await?;
    let secret_a = secret_for(&path(id_a));
    let queue = queue::fake();

    // No signature, a wrong one, an altered body, and A's signature on B's URL.
    call(&app, id_a, None, BODY).await.assert_status(401);
    call(&app, id_a, Some(&signature("SyntheticWrong", BODY)), BODY)
        .await
        .assert_status(401);
    call(
        &app,
        id_a,
        Some(&signature(&secret_a, BODY)),
        &BODY.replace("paid", "failed"),
    )
    .await
    .assert_status(401);
    call(&app, id_b, Some(&signature(&secret_a, BODY)), BODY)
        .await
        .assert_status(401);
    // A connection that does not exist.
    call(&app, id_b + 1000, Some(&signature(&secret_a, BODY)), BODY)
        .await
        .assert_status(401);

    queue.assert_not_pushed::<MolliePull>();

    Ok(())
}

// The pull reaches an active vereniging only, so a suspended one's call is refused too.
#[laravel::test(app = with_mollie)]
async fn a_call_for_a_suspended_vereniging_queues_nothing(app: Application) -> laravel::Result<()> {
    let (a, id_a) = subscribed(&app, "A").await?;
    a.scope(async || {
        let mut row = Vereniging::find_or_fail(a).await?;
        update!(row {
            status: VerenigingStatus::Suspended
        })
        .await
        .map(drop)
    })
    .await?;
    let queue = queue::fake();

    call(&app, id_a, Some(&signature(&secret_for(&path(id_a)), BODY)), BODY)
        .await
        .assert_status(401);

    queue.assert_not_pushed::<MolliePull>();

    Ok(())
}

// NOTE: Mollie docs `reference/webhooks-new.md`, "Retry schema": a call may come again; each pull
// it starts reads from Mollie and stores a movement once.
#[laravel::test(app = with_mollie)]
async fn a_repeated_call_books_nothing_twice(app: Application) -> laravel::Result<()> {
    let (a, id_a) = subscribed(&app, "A").await?;
    let secret_a = secret_for(&path(id_a));
    let queue = queue::fake();
    for _ in 0..2 {
        call(&app, id_a, Some(&signature(&secret_a, BODY)), BODY)
            .await
            .assert_ok();
    }
    let pushed: Vec<VerenigingId> = queue
        .pushed::<MolliePull>()
        .iter()
        .map(|pushed| pushed.job().vereniging)
        .collect();
    drop(queue);
    assert!(!pushed.is_empty() && pushed.iter().all(|vereniging| *vereniging == a));
    let _http = balance();

    // Every call's pull runs, as a retry of the queue would run it.
    for vereniging in [a, a] {
        queue::dispatch_sync(MolliePull { vereniging }).await?;
    }

    let ids: Vec<String> = stored(a).await?.into_iter().map(|row| row.mollie_id).collect();
    assert_eq!(ids, ["baltr_Synthetic02", "baltr_Synthetic03", "baltr_Synthetic04"]);

    Ok(())
}

// NOTE: ASVS 5.0 2.4.1: anti-automation. Each address gets 120 calls a minute, far above what
// Mollie sends; past it the call is refused before the signature is checked, and another address
// still gets through.
#[laravel::test(app = with_mollie)]
async fn one_address_past_its_allowance_is_refused(app: Application) -> laravel::Result<()> {
    let (a, id_a) = subscribed(&app, "A").await?;
    let signed = signature(&secret_for(&path(id_a)), BODY);
    let queue = queue::fake();

    // The window slides, so 120 calls that take longer than a minute would never reach the limit.
    app.freeze_time();
    for _ in 0..120 {
        call(&app, id_a, None, BODY).await.assert_status(401);
    }
    call(&app, id_a, Some(&signed), BODY)
        .await
        .assert_status(429)
        .assert_header("x-ratelimit-remaining", "0");
    queue.assert_not_pushed::<MolliePull>();

    app.post(path(id_a))
        .header("content-type", "application/json")
        .header("x-mollie-signature", &signed)
        .body(BODY.to_owned())
        .with_ip([203, 0, 113, 7])
        .await
        .assert_ok();
    queue.assert_pushed_where::<MolliePull>(|job| job.job().vereniging == a);

    app.travel(2.minutes());
    call(&app, id_a, Some(&signed), BODY).await.assert_ok();

    Ok(())
}

const MOLLIE_PAGE: &str = "/settings/koppelingen/mollie";
const RETRY: &str = "/integrations/mollie/webhook";

fn refusing() -> client::HttpFake {
    mollie(tokens(GRANTED)).with(
        "api.mollie.com/v2/webhooks*",
        client::response()
            .status(422)
            .json(json!({ "status": 422, "title": "Unprocessable Entity", "detail": "Invalid URL provided" })),
    )
}

async fn shown_webhook(app: &Application, vereniging: VerenigingId, user: &app::models::User) -> serde_json::Value {
    let page = as_user(app.get(MOLLIE_PAGE), vereniging, user).await;
    page.assert_inertia()
        .prop("details")
        .map(|details| details["webhook"].clone())
        .unwrap_or_default()
}

async fn retry(app: &Application, vereniging: VerenigingId, user: &app::models::User) -> serde_json::Value {
    let back = as_user(app.post(RETRY), vereniging, user).await;
    back.assert_redirect_to(MOLLIE_PAGE);
    let page = as_user(app.get(MOLLIE_PAGE).with_cookies_from(&back), vereniging, user).await;
    page.assert_inertia().page().flash["mollie"].clone()
}

// The page shows a subscription Mollie refused, and the penningmeester tries it again: a refusal
// keeps the notice and says so, a success removes it.
#[laravel::test(app = with_mollie)]
async fn the_penningmeester_retries_a_refused_subscription(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let _http = refusing();
        connect(&app, a, &pen).await;
    }
    assert_eq!(shown_webhook(&app, a, &pen).await, json!(false));

    {
        let _http = refusing();
        assert_eq!(retry(&app, a, &pen).await, json!("webhookRefused"));
    }
    assert_eq!(shown_webhook(&app, a, &pen).await, json!(false));

    let id = connection(a).await?.id;
    let mine = laravel::url::route(app::http::handlers::mollie_webhooks::store, id)?;
    let http = webhooks("https://elders.example.org/old");
    assert_eq!(retry(&app, a, &pen).await, json!("webhook"));
    http.assert_sent(|request: &Request| {
        request.method() == Method::POST
            && request.url().contains("/v2/webhooks")
            && request.data()["url"] == json!(mine)
    });
    assert_eq!(shown_webhook(&app, a, &pen).await, json!(true));
    assert_eq!(connection(a).await?.webhook_id.as_deref(), Some("hook_SyntheticNew"));

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn an_unreachable_mollie_keeps_the_notice(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let _http = refusing();
        connect(&app, a, &pen).await;
    }
    let _http = mollie(tokens(GRANTED)).with("api.mollie.com/v2/webhooks*", client::failed_connection());

    assert_eq!(retry(&app, a, &pen).await, json!("unreachable"));
    assert_eq!(shown_webhook(&app, a, &pen).await, json!(false));

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5: only the penningmeester changes an integration; the other roles
// read the page and its notice.
#[laravel::test(app = with_mollie)]
async fn only_the_penningmeester_retries_and_only_for_the_own_vereniging(app: Application) -> laravel::Result<()> {
    let cast = crate::roles::Cast::new(&app, "A").await?;
    {
        let _http = refusing();
        connect(&app, cast.id, &cast.pen).await;
    }
    let (b, pen_b) = vereniging(&app, "B").await?;
    let http = webhooks("https://elders.example.org/old");

    for reader in [&cast.bestuurslid, &cast.aspirant] {
        assert_eq!(shown_webhook(&app, cast.id, reader).await, json!(false));
        as_user(app.post(RETRY), cast.id, reader).await.assert_forbidden();
    }
    for outsider in [&cast.kascommissie, &cast.lid] {
        as_user(app.post(RETRY), cast.id, outsider).await.assert_forbidden();
    }
    // B has no Mollie connection of its own, so its penningmeester reaches nothing of A's.
    as_user(app.post(RETRY), b, &pen_b).await.assert_not_found();
    http.assert_not_sent(|request: &Request| {
        request.method() == Method::POST && request.url().contains("/v2/webhooks")
    });
    assert_eq!(connection(cast.id).await?.webhook_id, None);

    Ok(())
}
