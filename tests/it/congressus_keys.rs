// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Saving the Congressus API key, against a Congressus the HTTP fake plays with synthetic answers
//! shaped as the Congressus API v30 document: the check on save, the encrypted key, the roles and
//! verenigingen that may not, and the removal.

use app::config::services::OpenBao;
use app::models::{
    AuditAction, AuditRecord, CongressusKey, CongressusMemberSync, CongressusSync, Vereniging, VerenigingId,
    VerenigingStatus,
};
use laravel::http::client::{self, Request};
use laravel::model::update;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::roles::{Cast, as_user};
use crate::verenigingen::vereniging;

const KEY: &str = "SyntheticCongressusKey01";
const SETTINGS: &str = "/settings/koppelingen/congressus";
const CONGRESSUS: &str = "/integrations/congressus";
const CHECK: &str = "https://api.congressus.nl/v30/vat-categories";
const SYNC: &str = "/integrations/congressus/sync";

/// Fakes Congressus with `answer` to the key check; the key service runs for real.
fn congressus(answer: impl Into<client::FakeHandler>) -> client::HttpFake {
    let openbao = laravel::config()
        .section::<OpenBao>()
        .address
        .trim_end_matches('/')
        .to_owned();
    client::fake()
        .allow_stray_requests([format!("{openbao}/*")])
        .with("api.congressus.nl/v30/vat-categories*", answer)
}

fn categories() -> Value {
    json!({ "data": [], "has_next": false, "has_prev": false, "next_num": null, "prev_num": null, "page": 1, "pages": 0, "total": 0 })
}

async fn stored(vereniging: VerenigingId) -> laravel::Result<Option<CongressusKey>> {
    vereniging.scope(async || CongressusKey::of(vereniging).await).await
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

async fn save(app: &Application, vereniging: VerenigingId, user: &app::models::User, key: &str) -> TestResponse {
    as_user(app.post(CONGRESSUS).json(json!({ "key": key })), vereniging, user).await
}

// NOTE: Congressus API v30, "Authentication": the key goes as a bearer token; OpenCash keeps it
// encrypted under the vereniging's key (docs/ARCHITECTURE.md 4.1) and never shows it again.
#[laravel::test]
async fn the_penningmeester_saves_the_key_and_it_stays_encrypted(app: Application) -> laravel::Result<()> {
    let http = congressus(categories());
    let (a, pen) = vereniging(&app, "A").await?;

    save(&app, a, &pen, KEY).await.assert_redirect_to(SETTINGS);

    http.assert_sent(|request: &Request| {
        request.url().starts_with(CHECK) && request.has_header("authorization", &format!("Bearer {KEY}"))
    });
    let key = stored(a).await?.expect("a key");
    assert!(!key.key.windows(KEY.len()).any(|part| part == KEY.as_bytes()));
    assert_eq!(key.saved_by, pen.id);
    assert_eq!(actions(a, AuditAction::CongressusKeySaved).await?, 1);

    let page = as_user(app.get(SETTINGS), a, &pen).await;
    assert!(page.assert_inertia().prop("details").is_some_and(Value::is_object));
    assert!(!page.text().contains(KEY), "the key never reaches the page");

    Ok(())
}

#[laravel::test]
async fn replacing_the_key_keeps_one_row_and_audits_again(app: Application) -> laravel::Result<()> {
    let _http = congressus(categories());
    let (a, pen) = vereniging(&app, "A").await?;
    save(&app, a, &pen, KEY).await.assert_redirect_to(SETTINGS);
    let first = stored(a).await?.expect("a key");

    save(&app, a, &pen, "SyntheticCongressusKey02")
        .await
        .assert_redirect_to(SETTINGS);

    let second = stored(a).await?.expect("a key");
    assert_eq!(second.id, first.id);
    assert_ne!(second.key, first.key);
    assert_eq!(actions(a, AuditAction::CongressusKeySaved).await?, 2);

    Ok(())
}

// NOTE: decision on #1151 (owner, 2026-12-20): a saved or replaced key starts both syncs at once;
// "Nu ophalen" keeps the member sync's two-minute debounce.
#[laravel::test]
async fn saving_or_replacing_the_key_starts_both_syncs_at_once(app: Application) -> laravel::Result<()> {
    let _http = congressus(categories());
    let (a, pen) = vereniging(&app, "A").await?;
    let queue = queue::fake();

    save(&app, a, &pen, KEY).await.assert_redirect_to(SETTINGS);
    save(&app, a, &pen, "SyntheticCongressusKey02")
        .await
        .assert_redirect_to(SETTINGS);

    queue.assert_pushed_times::<CongressusSync>(2);
    queue.assert_pushed_times::<CongressusMemberSync>(2);
    assert!(
        queue
            .pushed::<CongressusSync>()
            .iter()
            .all(|job| job.vereniging == a && job.delay() == 0.seconds())
    );
    assert!(
        queue
            .pushed::<CongressusMemberSync>()
            .iter()
            .all(|job| job.vereniging == a && job.delay() == 0.seconds())
    );

    as_user(app.post(SYNC), a, &pen).await.assert_redirect_to(SETTINGS);
    queue.assert_pushed_where::<CongressusMemberSync>(|job| job.vereniging == a && job.delay() == 2.minutes());

    Ok(())
}

#[laravel::test]
async fn a_refused_or_forbidden_save_starts_no_sync(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let queue = queue::fake();
    {
        let _http = congressus(
            client::response()
                .status(401)
                .json(json!({ "message": "Unauthorized" })),
        );
        save(&app, cast.id, &cast.pen, KEY)
            .await
            .assert_invalid_messages(&[("key", "congressusRefused")]);
    }
    let _http = congressus(categories());
    for actor in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        save(&app, cast.id, actor, KEY).await.assert_forbidden();
    }

    queue.assert_not_pushed::<CongressusSync>();
    queue.assert_not_pushed::<CongressusMemberSync>();

    Ok(())
}

// NOTE: Congressus API v30, "Authentication": past its "Valid until" date a key gets 401 with
// "Your token has expired"; the penningmeester is told to extend it.
#[laravel::test]
async fn an_expired_refused_or_unreachable_check_stores_nothing(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    for (answer, message) in [
        (
            client::response()
                .status(401)
                .json(json!({ "message": "Your token has expired" })),
            "congressusExpired",
        ),
        (
            client::response()
                .status(401)
                .json(json!({ "message": "Unauthorized" })),
            "congressusRefused",
        ),
        (
            client::response().status(403).json(json!({ "message": "Forbidden" })),
            "congressusRefused",
        ),
        (
            client::response()
                .status(429)
                .header("Retry-After", "30")
                .json(json!({})),
            "congressusUnreachable",
        ),
        (client::response().status(500).json(json!({})), "congressusUnreachable"),
    ] {
        let _http = congressus(answer);
        save(&app, a, &pen, KEY)
            .await
            .assert_invalid_messages(&[("key", message)]);
    }
    {
        let _http = congressus(client::failed_connection());
        save(&app, a, &pen, KEY)
            .await
            .assert_invalid_messages(&[("key", "congressusUnreachable")]);
    }

    assert!(stored(a).await?.is_none());
    assert_eq!(actions(a, AuditAction::CongressusKeySaved).await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_key_with_spaces_or_none_is_refused_before_congressus_is_asked(app: Application) -> laravel::Result<()> {
    let http = congressus(categories());
    let (a, pen) = vereniging(&app, "A").await?;

    save(&app, a, &pen, "").await.assert_invalid(&["key"]);
    save(&app, a, &pen, "two parts").await.assert_invalid(&["key"]);
    save(&app, a, &pen, &"k".repeat(513)).await.assert_invalid(&["key"]);

    http.assert_not_sent(|request: &Request| request.url().starts_with(CHECK));
    assert!(stored(a).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_saves_or_removes_the_key(app: Application) -> laravel::Result<()> {
    let http = congressus(categories());
    let cast = Cast::new(&app, "A").await?;
    save(&app, cast.id, &cast.pen, KEY).await.assert_redirect_to(SETTINGS);

    for actor in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        save(&app, cast.id, actor, "SyntheticCongressusKey02")
            .await
            .assert_forbidden();
        as_user(app.delete(CONGRESSUS), cast.id, actor).await.assert_forbidden();
    }

    assert!(stored(cast.id).await?.is_some());
    assert_eq!(actions(cast.id, AuditAction::CongressusKeySaved).await?, 1);
    assert_eq!(actions(cast.id, AuditAction::CongressusKeyRemoved).await?, 0);
    let checks = http
        .sent()
        .iter()
        .filter(|request| request.url().starts_with(CHECK))
        .count();
    assert_eq!(checks, 1);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.3 and ASVS 5.0 8.3.1: a vereniging the OpenCash team has not
// approved reaches no third party, enforced by the policy.
#[laravel::test]
async fn a_vereniging_that_is_not_approved_cannot_save_a_key(app: Application) -> laravel::Result<()> {
    let http = congressus(categories());
    let (a, pen) = vereniging(&app, "A").await?;

    for status in [
        VerenigingStatus::Pending,
        VerenigingStatus::Rejected,
        VerenigingStatus::Suspended,
    ] {
        a.scope(async || {
            let mut row = Vereniging::find_or_fail(a).await?;
            update!(row { status }).await.map(drop)
        })
        .await?;
        save(&app, a, &pen, KEY).await.assert_forbidden();
    }

    assert!(stored(a).await?.is_none());
    http.assert_not_sent(|request: &Request| request.url().starts_with(CHECK));

    Ok(())
}

#[laravel::test]
async fn another_vereniging_never_sees_replaces_or_removes_the_key(app: Application) -> laravel::Result<()> {
    let _http = congressus(categories());
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    save(&app, a, &pen_a, KEY).await.assert_redirect_to(SETTINGS);
    let before = stored(a).await?.expect("a key");

    let page = as_user(app.get(SETTINGS), b, &pen_b).await;
    assert_eq!(page.assert_inertia().prop("details"), Some(&Value::Null));
    as_user(app.delete(CONGRESSUS), b, &pen_b).await.assert_not_found();
    save(&app, b, &pen_b, "SyntheticCongressusKey02")
        .await
        .assert_redirect_to(SETTINGS);

    let after = stored(a).await?.expect("a key");
    assert_eq!(after.key, before.key);
    assert_ne!(stored(b).await?.expect("b's own key").id, after.id);

    Ok(())
}

#[laravel::test]
async fn removing_the_key_forgets_it_with_an_audit_record(app: Application) -> laravel::Result<()> {
    let _http = congressus(categories());
    let (a, pen) = vereniging(&app, "A").await?;
    save(&app, a, &pen, KEY).await.assert_redirect_to(SETTINGS);

    as_user(app.delete(CONGRESSUS), a, &pen)
        .await
        .assert_redirect_to(SETTINGS);

    assert!(stored(a).await?.is_none());
    assert_eq!(actions(a, AuditAction::CongressusKeyRemoved).await?, 1);
    as_user(app.delete(CONGRESSUS), a, &pen).await.assert_not_found();

    Ok(())
}

// NOTE: OWASP ASVS 5.0 15.2.2: an answer of Congressus is read within a size cap, so one past it
// is refused before it takes the memory of the server.
#[laravel::test]
async fn an_answer_of_congressus_past_the_size_cap_is_refused(_app: Application) -> laravel::Result<()> {
    let congressus = app::congressus::Congressus::new(app::models::VerenigingId::from(1), "synthetic-key".to_owned());
    {
        let _http = client::fake().with(CHECK, client::response().body(" ".repeat(9 * 1024 * 1024)));
        assert!(matches!(
            congressus.check().await,
            Err(app::congressus::CongressusError::Unreadable)
        ));
    }
    let _http = client::fake().with(CHECK, client::response().body("[]"));
    assert!(congressus.check().await.is_ok());

    Ok(())
}
