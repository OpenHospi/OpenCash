// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Congressus webhooks and the role watch (#56, #856), against a Congressus the HTTP fake
//! plays with synthetic answers shaped as the Congressus API v30 document. A signed call only
//! queues the watch; the watch reads Congressus itself and tells the penningmeester once when a
//! membership behind a confirmed role ended, and the role stays.

use std::sync::{Arc, Mutex};

use app::config::services::OpenBao;
use app::congressus::webhooks::signed;
use app::mail::EndedMail;
use app::models::{
    CongressusMemberChange, CongressusMemberSync, CongressusRoleWatch, CongressusWebhook, RoleKind, VerenigingId,
};
use laravel::http::Method;
use laravel::http::client::{self, Request};
use laravel::mail;
use laravel::model::create;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::{Value, json};

use crate::roles::{Cast, as_user};

const KEY: &str = "SyntheticCongressusKey01";
const PAGE: &str = "/settings/users/congressus-roles";
const SECRET: &str = "SyntheticSigningSecret01";
const BODY: &str = r#"{"webhook_id":901,"webhook_event":"group_membership","webhook_event_trigger":"group_membership_updated","created":"2026-12-18T12:00:00","data":[{"id":702}]}"#;

fn page(data: Value) -> Value {
    json!({ "data": data, "has_next": false, "has_prev": false, "next_num": null, "prev_num": null, "total": 0 })
}

/// Fakes Congressus with group 70 ("Bestuur"), where the aspirant (member 22) is a member until
/// 31 December 2026. A created webhook answers with `secret`; the URLs it was given are kept.
fn congressus(secret: Option<&'static str>, urls: Arc<Mutex<Vec<String>>>) -> client::HttpFake {
    let openbao = laravel::config()
        .section::<OpenBao>()
        .address
        .trim_end_matches('/')
        .to_owned();
    client::fake()
        .allow_stray_requests([format!("{openbao}/*")])
        .with("api.congressus.nl/v30/vat-categories*", page(json!([])))
        .with(
            "api.congressus.nl/v30/groups/memberships*",
            page(json!([{ "id": 702, "member_id": 22, "group_id": 70, "start": "2026-09-01", "end": "2026-12-31", "function": "Secretaris" }])),
        )
        .with(
            "api.congressus.nl/v30/groups/70",
            json!({ "id": 70, "folder_id": 9, "name": "Bestuur", "slug": "bestuur" }),
        )
        .with(
            "api.congressus.nl/v30/groups*",
            page(json!([{ "id": 70, "folder_id": 9, "name": "Bestuur", "slug": "bestuur" }])),
        )
        .with(
            "api.congressus.nl/v30/members/22",
            json!({ "id": 22, "first_name": "Aspirant", "primary_last_name_main": "Synthetisch", "email": "aspirant@example.test" }),
        )
        .with("api.congressus.nl/v30/webhooks*", move |request: &Request| {
            if request.method() == Method::DELETE {
                return client::response().status(204);
            }
            let data = request.data();
            let mut urls = urls.lock().expect("the URLs");
            urls.push(data["url"].as_str().unwrap_or_default().to_owned());
            let id = 900 + i64::try_from(urls.len()).unwrap_or_default();
            client::response().status(201).json(json!({
                "id": id, "url": data["url"], "signal": data["signal"], "version": "v30",
                "headers": {}, "http_basic_auth_enabled": false, "signing_secret": secret,
            }))
        })
}

/// The path of a webhook URL OpenCash gave Congressus.
fn path(url: &str) -> String {
    url.find("/api/").map(|at| url[at..].to_owned()).unwrap_or_default()
}

fn signature(timestamp: i64, body: &str) -> String {
    let key = aws_lc_rs::hmac::Key::new(aws_lc_rs::hmac::HMAC_SHA256, SECRET.as_bytes());
    let tag = aws_lc_rs::hmac::sign(&key, format!("{timestamp}.{body}").as_bytes());
    let hex: String = tag.as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
    format!("sha256={hex}")
}

async fn call(app: &Application, path: &str, signed: Option<(i64, String)>) -> TestResponse {
    call_with(app, path, signed, BODY).await
}

async fn call_with(app: &Application, path: &str, signed: Option<(i64, String)>, body: &str) -> TestResponse {
    let request = app
        .post(path)
        .header("content-type", "application/json")
        .body(body.to_owned());
    match signed {
        Some((timestamp, signature)) => {
            request
                .header("x-congressus-timestamp", timestamp.to_string())
                .header("x-congressus-signature", signature)
                .await
        }
        None => request.await,
    }
}

fn now() -> i64 {
    laravel::now().timestamp().as_second()
}

/// Connects Congressus, maps group 70 to the bestuur, and confirms the aspirant's proposal on
/// 18 December 2026.
async fn confirmed(app: &Application, cast: &Cast) -> laravel::Result<()> {
    app.travel_to(date(2026, 12, 18).at(12, 0, 0, 0).in_tz("Europe/Amsterdam")?);
    as_user(
        app.post("/integrations/congressus").json(json!({ "key": KEY })),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect_to("/settings/koppelingen/congressus");
    as_user(
        app.post(PAGE).json(json!({ "group_id": 70, "kind": "bestuur" })),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect_to(PAGE);
    as_user(app.post(format!("{PAGE}/sync")), cast.id, &cast.pen)
        .await
        .assert_redirect_to(PAGE);
    let id = as_user(app.get(PAGE), cast.id, &cast.pen)
        .await
        .assert_inertia()
        .prop("proposals")
        .and_then(|proposals| proposals[0]["id"].as_i64())
        .or_abort(404)?;
    as_user(
        app.post(format!("/settings/users/role-proposals/{id}/confirmation"))
            .json(json!({})),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect_to(PAGE);
    assert_eq!(cast.kind(&cast.aspirant).await?, Some(RoleKind::Bestuur));

    Ok(())
}

async fn webhooks(vereniging: VerenigingId) -> laravel::Result<Vec<CongressusWebhook>> {
    vereniging
        .scope(async || {
            CongressusWebhook::query()
                .filter(CongressusWebhook::vereniging_id.eq(vereniging))
                .order_by(CongressusWebhook::id)
                .get()
                .await
        })
        .await
}

// NOTE: Congressus API v30, "Verifying signatures": the HMAC-SHA256 of `<timestamp>.<body>`,
// compared in constant time, and a timestamp less than 300 seconds off.
#[test]
fn a_signature_covers_the_timestamp_and_the_raw_body() {
    let at = 1_797_000_000;
    let good = signature(at, BODY);
    assert!(signed(SECRET.as_bytes(), &at.to_string(), &good, BODY.as_bytes(), at));
    assert!(signed(
        SECRET.as_bytes(),
        &at.to_string(),
        &good,
        BODY.as_bytes(),
        at + 299
    ));
    assert!(signed(
        SECRET.as_bytes(),
        &at.to_string(),
        &good,
        BODY.as_bytes(),
        at - 299
    ));
    assert!(
        !signed(SECRET.as_bytes(), &at.to_string(), &good, BODY.as_bytes(), at + 300),
        "stale"
    );
    assert!(
        !signed(SECRET.as_bytes(), &at.to_string(), &good, BODY.as_bytes(), at - 300),
        "ahead"
    );
    assert!(
        !signed(SECRET.as_bytes(), &(at + 1).to_string(), &good, BODY.as_bytes(), at),
        "another timestamp"
    );
    assert!(
        !signed(
            SECRET.as_bytes(),
            &at.to_string(),
            &good,
            BODY.replace("702", "703").as_bytes(),
            at
        ),
        "another body"
    );
    assert!(
        !signed(b"SyntheticWrong", &at.to_string(), &good, BODY.as_bytes(), at),
        "another secret"
    );
    assert!(!signed(
        SECRET.as_bytes(),
        &at.to_string(),
        good.trim_start_matches("sha256="),
        BODY.as_bytes(),
        at
    ));
    assert!(!signed(SECRET.as_bytes(), "soon", &good, BODY.as_bytes(), at));
}

// NOTE: Congressus API v30 OpenAPI, `POST /v30/webhooks`: one webhook per signal, each with its own
// signing secret, which OpenCash keeps encrypted.
#[laravel::test]
async fn the_watch_registers_a_signed_webhook_per_signal(app: Application) -> laravel::Result<()> {
    let urls = Arc::new(Mutex::new(Vec::new()));
    let http = congressus(Some(SECRET), Arc::clone(&urls));
    let cast = Cast::new(&app, "A").await?;
    confirmed(&app, &cast).await?;

    CongressusRoleWatch::run(cast.id).await?;
    CongressusRoleWatch::run(cast.id).await?;

    let registered = webhooks(cast.id).await?;
    let signals: Vec<&str> = registered.iter().map(|webhook| webhook.signal.as_str()).collect();
    assert_eq!(signals, ["member", "group_membership"]);
    assert!(registered.iter().all(|webhook| webhook.congressus_id.is_some()));
    let sealed = registered[0].signing_secret.clone().unwrap_or_default();
    assert!(
        !String::from_utf8_lossy(&sealed).contains(SECRET),
        "the secret is encrypted"
    );
    let urls = urls.lock().expect("the URLs").clone();
    assert_eq!(urls.len(), 2, "a second run registers nothing again");
    assert_ne!(urls[0], urls[1], "each webhook has its own URL");
    assert!(
        urls.iter()
            .all(|url| path(url).starts_with("/api/webhooks/congressus/"))
    );
    http.assert_sent(|request: &Request| request.method() == Method::POST && request.data()["signal"] == "member");

    Ok(())
}

// NOTE: Congressus API v30, "Verifying signatures": an unsigned webhook cannot be told from a forged
// call, so it is deleted again.
#[laravel::test]
async fn a_webhook_without_a_signing_secret_is_deleted_again(app: Application) -> laravel::Result<()> {
    let http = congressus(None, Arc::new(Mutex::new(Vec::new())));
    let cast = Cast::new(&app, "A").await?;
    confirmed(&app, &cast).await?;

    CongressusRoleWatch::run(cast.id).await?;

    assert!(webhooks(cast.id).await?.is_empty());
    http.assert_sent(|request: &Request| {
        request.method() == Method::DELETE && request.url().ends_with("/v30/webhooks/901")
    });

    Ok(())
}

// NOTE: Congressus API v30, "Verifying signatures" and .claude/rules/reliability.md: a call only
// queues the watch, and only with a valid signature less than five minutes old.
#[laravel::test]
async fn only_a_signed_recent_call_queues_the_watch(app: Application) -> laravel::Result<()> {
    let urls = Arc::new(Mutex::new(Vec::new()));
    let _http = congressus(Some(SECRET), Arc::clone(&urls));
    let cast = Cast::new(&app, "A").await?;
    let other = Cast::new(&app, "B").await?;
    confirmed(&app, &cast).await?;
    CongressusRoleWatch::run(cast.id).await?;
    // The webhooks register in the order of `SIGNALS`: member, then group_membership.
    let (member_hook, hook) = {
        let urls = urls.lock().expect("the URLs");
        (path(&urls[0]), path(&urls[1]))
    };
    let queue = queue::fake();

    call(&app, &hook, None).await.assert_status(401);
    call(&app, &hook, Some((now(), signature(now(), "{}"))))
        .await
        .assert_status(401);
    call(&app, &hook, Some((now(), "sha256=00".to_owned())))
        .await
        .assert_status(401);
    let stale = now() - 301;
    call(&app, &hook, Some((stale, signature(stale, BODY))))
        .await
        .assert_status(401);
    call(
        &app,
        "/api/webhooks/congressus/SyntheticUnknownToken",
        Some((now(), signature(now(), BODY))),
    )
    .await
    .assert_status(401);
    queue.assert_not_pushed::<CongressusRoleWatch>();

    call(&app, &hook, Some((now(), signature(now(), BODY))))
        .await
        .assert_ok();
    call(&app, &hook, Some((now(), signature(now(), BODY))))
        .await
        .assert_ok();
    queue.assert_pushed_where::<CongressusRoleWatch>(|job| job.job().vereniging == cast.id);
    queue.assert_not_pushed_where::<CongressusRoleWatch>(|job| job.job().vereniging == other.id);
    // NOTE: decision on #1054 (2026-12-19): a group membership call starts the role watch only, a
    // member call the member sync only.
    queue.assert_not_pushed::<CongressusMemberSync>();
    let pushed = queue.pushed::<CongressusRoleWatch>().len();
    call(&app, &member_hook, Some((now(), signature(now(), BODY))))
        .await
        .assert_ok();
    queue.assert_pushed_where::<CongressusMemberChange>(|job| {
        job.job().vereniging == cast.id && job.job().member == 702
    });
    queue.assert_not_pushed::<CongressusMemberSync>();
    assert_eq!(queue.pushed::<CongressusRoleWatch>().len(), pushed);

    Ok(())
}

// NOTE: Congressus API v30, "Webhooks": Congressus checks the URL before it answers the
// registration, when OpenCash has no secret yet; that call is answered and acts on nothing.
#[laravel::test]
async fn a_call_while_the_registration_runs_is_answered_and_queues_nothing(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let _http = congressus(Some(SECRET), Arc::new(Mutex::new(Vec::new())));
    as_user(
        app.post("/integrations/congressus").json(json!({ "key": KEY })),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect_to("/settings/koppelingen/congressus");
    let token = "SyntheticPendingToken";
    let token_hash = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, token.as_bytes())
        .as_ref()
        .to_vec();
    cast.id
        .scope(async || {
            create!(CongressusWebhook {
                vereniging_id: cast.id,
                signal: "member".to_owned(),
                token_hash,
            })
            .await
            .map(drop)
        })
        .await?;
    let queue = queue::fake();

    call(&app, &format!("/api/webhooks/congressus/{token}"), None)
        .await
        .assert_ok();
    queue.assert_not_pushed::<CongressusRoleWatch>();

    Ok(())
}

// NOTE: decision 5 on #56 and ASVS 5.0 8.3.2: the penningmeester hears once, the same day, that a
// membership behind a confirmed role ended; the role stays until a person changes it.
#[laravel::test]
async fn an_ended_membership_tells_the_penningmeester_once_and_keeps_the_role(app: Application) -> laravel::Result<()> {
    let _http = congressus(Some(SECRET), Arc::new(Mutex::new(Vec::new())));
    let cast = Cast::new(&app, "A").await?;
    let other = Cast::new(&app, "B").await?;
    confirmed(&app, &cast).await?;
    let mail = mail::fake();

    CongressusRoleWatch::run(cast.id).await?;
    mail.assert_nothing_sent();
    as_user(app.get(PAGE), cast.id, &cast.pen)
        .await
        .assert_inertia()
        .has_count("ended", 0);

    app.travel_to(date(2027, 1, 1).at(7, 0, 0, 0).in_tz("Europe/Amsterdam")?);
    CongressusRoleWatch::run(cast.id).await?;
    CongressusRoleWatch::run(cast.id).await?;

    let pen = cast.id.scope(async || cast.pen.person().await).await?;
    mail.assert_sent_to::<EndedMail>(pen.email.as_str());
    mail.assert_sent_times::<EndedMail>(1);
    mail.assert_sent_where::<EndedMail>(|sent| sent.html().is_some_and(|html| html.contains("Aspirant Synthetisch")));
    assert_eq!(
        cast.kind(&cast.aspirant).await?,
        Some(RoleKind::Bestuur),
        "the role stays"
    );
    as_user(app.get(PAGE), cast.id, &cast.pen)
        .await
        .assert_inertia()
        .has_count("ended", 1)
        .equals("ended.0.name", "Aspirant Synthetisch")
        .equals("ended.0.kind", "bestuur")
        .equals("ended.0.endedOn", "2027-01-01");
    as_user(app.get(PAGE), other.id, &other.pen)
        .await
        .assert_inertia()
        .has_count("ended", 0);

    Ok(())
}

// NOTE: Congressus API v30 OpenAPI, `DELETE /v30/webhooks/{obj_id}`: removing the key removes the
// webhooks OpenCash registered with it.
#[laravel::test]
async fn removing_the_key_deletes_the_webhooks(app: Application) -> laravel::Result<()> {
    let http = congressus(Some(SECRET), Arc::new(Mutex::new(Vec::new())));
    let cast = Cast::new(&app, "A").await?;
    confirmed(&app, &cast).await?;
    CongressusRoleWatch::run(cast.id).await?;
    assert_eq!(webhooks(cast.id).await?.len(), 2);

    as_user(app.delete("/integrations/congressus"), cast.id, &cast.pen)
        .await
        .assert_redirect_to("/settings/koppelingen/congressus");

    assert!(webhooks(cast.id).await?.is_empty());
    for id in [901, 902] {
        http.assert_sent(|request: &Request| {
            request.method() == Method::DELETE && request.url().ends_with(&format!("/v30/webhooks/{id}"))
        });
    }

    Ok(())
}

// NOTE: #1054: a member call reads each member it names, up to `ONE_BY_ONE`; a call naming more, or
// none, starts the full member sync, which reads a page of members per request.
#[laravel::test]
async fn a_member_call_naming_many_members_starts_the_full_sync(app: Application) -> laravel::Result<()> {
    let urls = Arc::new(Mutex::new(Vec::new()));
    let _http = congressus(Some(SECRET), Arc::clone(&urls));
    let cast = Cast::new(&app, "A").await?;
    confirmed(&app, &cast).await?;
    CongressusRoleWatch::run(cast.id).await?;
    let member_hook = path(&urls.lock().expect("the URLs")[0]);
    let queue = queue::fake();
    let body = |ids: Vec<i64>| {
        let data: Vec<Value> = ids.into_iter().map(|id| json!({ "id": id })).collect();
        json!({ "webhook_id": 900, "webhook_event": "member", "webhook_event_trigger": "member_updated", "created": "2026-12-18T12:00:00", "data": data }).to_string()
    };
    let send = async |body: String| {
        let at = now();
        call_with(&app, &member_hook, Some((at, signature(at, &body))), &body)
            .await
            .assert_ok();
    };

    send(body(vec![41, 42, 41])).await;
    queue.assert_pushed_times::<CongressusMemberChange>(2);
    queue.assert_not_pushed::<CongressusMemberSync>();

    send(body((1..=11).collect())).await;
    send(json!({ "webhook_id": 900, "data": [] }).to_string()).await;
    queue.assert_pushed_times::<CongressusMemberChange>(2);
    queue.assert_pushed_times::<CongressusMemberSync>(2);

    Ok(())
}
