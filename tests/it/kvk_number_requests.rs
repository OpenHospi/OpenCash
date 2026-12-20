// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A vereniging that signed up without a KvK number asks for it later, once: the bestuur looks it
//! up at free.bedrijfsdata.nl against recorded synthetic answers, compares the registered name and
//! place, and asks the OpenCash team; a number the lookup does not know or another administration
//! holds is refused (decision on #1205).

use app::mail::VerenigingDetailsNotice;
use app::models::{AuditAction, AuditRecord, KvkNumberRequest, User, Vereniging, VerenigingId};
use laravel::db;
use laravel::http::client;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::roles::{Cast, as_user};
use crate::signup::{found, kvk_answers};

const SETTINGS: &str = "/settings/vereniging";
const LOOKUP: &str = "/settings/vereniging/kvk-nummer";
const ASK: &str = "/settings/vereniging/kvk-nummer/aanvraag";
const KVK: &str = "90000001";

async fn look_up(app: &Application, cast: &Cast, user: &User, number: &str) -> TestResponse {
    as_user(
        app.post(LOOKUP).from(SETTINGS).json(json!({ "kvk": number })),
        cast.id,
        user,
    )
    .await
}

/// Asks for the number `looked_up` carries in its session, as the confirmation does.
async fn ask(app: &Application, cast: &Cast, user: &User, looked_up: &TestResponse) -> TestResponse {
    let kept = looked_up.session("kvk_number_lookup").cloned().unwrap_or(Value::Null);
    as_user(
        app.post(ASK)
            .from(SETTINGS)
            .json(json!({ "kvk": "" }))
            .with_session(json!({ "kvk_number_lookup": kept })),
        cast.id,
        user,
    )
    .await
}

async fn requests(vereniging: VerenigingId) -> laravel::Result<Vec<KvkNumberRequest>> {
    vereniging.scope(async || KvkNumberRequest::query().get().await).await
}

async fn set_number(vereniging: VerenigingId, number: &str) -> laravel::Result<()> {
    vereniging
        .scope(async || {
            db::query!("UPDATE verenigingen SET kvk_number = {number} WHERE id = {vereniging}")
                .update()
                .await
                .map(drop)
        })
        .await
}

fn error(response: &TestResponse) -> Value {
    response.json()["errors"]["kvk"][0].clone()
}

// NOTE: decision on #1205 (owner, 2026-12-20): the add form shows only while no KvK number is set,
// and only to the bestuur.
#[laravel::test]
async fn only_the_bestuur_of_a_vereniging_without_a_number_may_ask(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    let b = Cast::new(&app, "B").await?;
    set_number(b.id, "90000002").await?;
    let kvk = kvk_answers(found());

    for user in [&a.pen, &a.bestuurslid] {
        as_user(app.get(SETTINGS), a.id, user)
            .await
            .assert_inertia()
            .equals("canAskKvk", true)
            .equals("kvk", Value::Null);
    }
    as_user(app.get(SETTINGS), a.id, &a.aspirant)
        .await
        .assert_inertia()
        .equals("canAskKvk", false);
    for user in [&a.kascommissie, &a.lid] {
        as_user(app.get(SETTINGS), a.id, user).await.assert_forbidden();
    }
    for user in [&a.aspirant, &a.kascommissie, &a.lid] {
        look_up(&app, &a, user, KVK).await.assert_forbidden();
        as_user(app.post(ASK).json(json!({})), a.id, user)
            .await
            .assert_forbidden();
    }
    for user in [&b.pen, &b.bestuurslid] {
        as_user(app.get(SETTINGS), b.id, user)
            .await
            .assert_inertia()
            .equals("canAskKvk", false)
            .equals("kvk", "90000002");
        look_up(&app, &b, user, KVK).await.assert_forbidden();
    }
    kvk.assert_not_sent(|request| request.url().contains("bedrijfsdata"));
    assert!(requests(a.id).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn the_bestuur_asks_for_a_number_it_looked_up(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    let b = Cast::new(&app, "B").await?;
    let _kvk = kvk_answers(found());
    let queue = queue::fake();

    let looked_up = look_up(&app, &a, &a.bestuurslid, KVK).await;
    looked_up.assert_redirect_to(SETTINGS);
    let kept = looked_up
        .session("kvk_number_lookup")
        .cloned()
        .expect("a looked-up number");
    as_user(
        app.get(SETTINGS).with_session(json!({ "kvk_number_lookup": kept })),
        a.id,
        &a.bestuurslid,
    )
    .await
    .assert_inertia()
    .equals("name", "A")
    .equals("kvkLookedUp.number", KVK)
    .equals("kvkLookedUp.name", "Synthetica")
    .equals("kvkLookedUp.city", "Utrecht")
    .equals("kvkLookedUp.check", "passed");
    assert!(requests(a.id).await?.is_empty(), "the lookup asks nothing yet");

    ask(&app, &a, &a.bestuurslid, &looked_up)
        .await
        .assert_redirect_to(SETTINGS);
    let asked = requests(a.id).await?;
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].kvk_number, KVK);
    assert_eq!(asked[0].registered_name.as_deref(), Some("Synthetica"));
    assert_eq!(asked[0].decision, None);
    let vereniging = a.id.scope(async || Vereniging::find_or_fail(a.id).await).await?;
    assert_eq!(vereniging.kvk_number, None, "the number waits for the team");
    let audited =
        a.id.scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::KvkNumberRequested))
                .get()
                .await
        })
        .await?;
    assert_eq!(audited.len(), 1);
    assert_eq!(
        audited[0].subject_id, asked[0].id,
        "the request is an audit record with ids only"
    );
    assert_eq!(audited[0].actor_id, Some(a.bestuurslid.id));
    let pushed = queue.pushed::<VerenigingDetailsNotice>();
    assert_eq!(pushed.len(), 1);
    let job = pushed[0].job();
    assert!(job.kvk && !job.name && !job.notices);
    assert_eq!(job.vereniging, a.id);

    // Asked once: the form is gone, and a second request is refused.
    as_user(app.get(SETTINGS), a.id, &a.pen)
        .await
        .assert_inertia()
        .equals("canAskKvk", false)
        .equals("kvkAsked.number", KVK);
    look_up(&app, &a, &a.pen, "90000003").await.assert_forbidden();
    ask(&app, &a, &a.pen, &looked_up).await.assert_forbidden();
    assert_eq!(requests(a.id).await?.len(), 1);
    // B sees nothing of A's request.
    as_user(app.get(SETTINGS), b.id, &b.pen)
        .await
        .assert_inertia()
        .equals("canAskKvk", true)
        .equals("kvkAsked", Value::Null);
    assert!(requests(b.id).await?.is_empty());

    Ok(())
}

// NOTE: decision on #1205 (owner, 2026-12-20): a number the lookup does not find is refused; a
// lookup that fails asks to try again and never becomes a request.
#[laravel::test]
async fn a_number_the_lookup_does_not_find_is_refused(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    let b = Cast::new(&app, "B").await?;
    for (answer, message) in [
        (
            client::FakeHandler::from(json!({ "status": "ok", "found": 0, "kvk": [] })),
            "kvkNotFound",
        ),
        (client::failed_connection(), "kvkUnavailable"),
        (503_u16.into(), "kvkUnavailable"),
    ] {
        let _kvk = kvk_answers(answer);
        let refused = look_up(&app, &a, &a.pen, KVK).await;
        refused.assert_status(422);
        assert_eq!(error(&refused), message);
        assert!(refused.session("kvk_number_lookup").is_none());
    }
    look_up(&app, &a, &a.pen, "9000000").await.assert_invalid(&["kvk"]);
    assert!(requests(a.id).await?.is_empty());

    // B finds the same number and may ask for it: nothing of A's refusals stays.
    let _kvk = kvk_answers(found());
    look_up(&app, &b, &b.pen, KVK).await.assert_redirect_to(SETTINGS);

    Ok(())
}

// NOTE: #573: one administration per KvK number (docs/ARCHITECTURE.md 4.3); the refusal names the
// takeover by request.
#[laravel::test]
async fn a_number_another_administration_holds_is_refused(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    let b = Cast::new(&app, "B").await?;
    let kvk = kvk_answers(found());

    // B looks the number up while it is free, then A gets it before B asks.
    let looked_up = look_up(&app, &b, &b.pen, KVK).await;
    looked_up.assert_redirect_to(SETTINGS);
    set_number(a.id, KVK).await?;
    let refused = ask(&app, &b, &b.pen, &looked_up).await;
    refused.assert_status(422);
    assert_eq!(error(&refused), "kvkInUse");
    assert!(requests(b.id).await?.is_empty());

    let refused = look_up(&app, &b, &b.pen, KVK).await;
    refused.assert_status(422);
    assert_eq!(error(&refused), "kvkInUse");
    assert_eq!(
        kvk.sent()
            .iter()
            .filter(|request| request.url().contains("bedrijfsdata"))
            .count(),
        1,
        "a number in use is refused before the lookup"
    );
    assert!(requests(b.id).await?.is_empty());

    Ok(())
}
