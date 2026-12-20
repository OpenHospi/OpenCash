// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The team's queue of KvK numbers verenigingen ask for after their signup: support and the bestuur
//! approve one, which sets the number, or reject it with a reason the bestuur reads in the app and
//! hears by mail once; a passing signed extract moves a request up (decision on #1205).

use app::mail::{DecisionMail, DecisionMailing};
use app::models::{KvkNumberDecision, KvkNumberRequest, decision};
use laravel::mail;
use laravel::queue;

use super::*;
use crate::roles::{Cast, as_user};
use crate::signup::kvk_answers;

const SETTINGS: &str = "/settings/vereniging";

/// The answer of free.bedrijfsdata.nl for an active legal entity with `number`.
fn found(number: &str) -> Value {
    json!({ "status": "ok", "found": 1, "kvk": [
        { "id": 1, "coc": number, "vestiging": "000000000001", "name": "Synthetica", "city": "Utrecht", "type": "Rechtspersoon", "active": 1 }
    ] })
}

/// Lets the penningmeester of `cast` look `number` up and ask the team for it.
async fn asked(app: &Application, cast: &Cast, number: &str) -> laravel::Result<i64> {
    let _kvk = kvk_answers(found(number));
    let looked_up = as_user(
        app.post("/settings/vereniging/kvk-nummer")
            .from(SETTINGS)
            .json(json!({ "kvk": number })),
        cast.id,
        &cast.pen,
    )
    .await;
    looked_up.assert_redirect_to(SETTINGS);
    let kept = looked_up
        .session("kvk_number_lookup")
        .cloned()
        .expect("a looked-up number");
    as_user(
        app.post("/settings/vereniging/kvk-nummer/aanvraag")
            .from(SETTINGS)
            .with_session(json!({ "kvk_number_lookup": kept })),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect_to(SETTINGS);
    let open = cast.id.scope(async || KvkNumberRequest::open(cast.id).await).await?;
    Ok(open.expect("an open request").id)
}

async fn number_of(vereniging: VerenigingId) -> laravel::Result<Option<String>> {
    vereniging
        .scope(async || Vereniging::find_or_fail(vereniging).await)
        .await
        .map(|vereniging| vereniging.kvk_number)
}

async fn mailed(app: &Application, vereniging: VerenigingId, text: &str) -> laravel::Result<()> {
    let queued = queue::fake();
    decision::send_due().await?;
    decision::send_due().await?;
    let pushed = queued.pushed::<DecisionMailing>();
    assert_eq!(pushed.len(), 1, "the bestuur hears the decision once");
    let notice = pushed.first().map(|job| job.job().notice).expect("a job");
    let sent = mail::fake();
    app.job(DecisionMailing { notice, vereniging }).await.assert_succeeded();
    sent.assert_sent_where::<DecisionMail>(|mail| mail.html().unwrap_or_default().contains(text));
    Ok(())
}

// NOTE: decision on #1205 (owner, 2026-12-20): the number takes effect only when the team approves.
#[laravel::test]
async fn the_team_approves_a_kvk_number_asked_for_later(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_kvk_approval", 4, &SIGN_IN, async |app| {
        let a = Cast::new(app, "A").await?;
        let b = Cast::new(app, "B").await?;
        let first = asked(app, &a, "90000011").await?;
        asked(app, &b, "90000012").await?;

        let google = Google::new();
        let support = signed_in(app, &google, &SUPPORTER).await;
        let queue_page = app.get("/admin/aanmeldingen").with_cookies_from(&support).await;
        let page = queue_page.assert_ok().assert_inertia();
        assert_eq!(
            page.prop("kvkRequests").and_then(Value::as_array).map(Vec::len),
            Some(2)
        );
        page.equals("kvkRequests.0.id", first)
            .equals("kvkRequests.0.name", "A")
            .equals("kvkRequests.0.kvk_number", "90000011")
            .equals("kvkRequests.0.registered_name", "Synthetica")
            .equals("kvkRequests.0.kvk_check", "passed")
            .equals("kvkRequests.0.fast_lane", false)
            .equals("kvkRequests.0.in_use", false);

        // NOTE: docs/ARCHITECTURE.md 4.3: support decides as the bestuur does.
        app.post(format!("/admin/kvk-nummers/{first}/approval"))
            .with_cookies_from(&support)
            .await
            .assert_redirect_to("/admin/aanmeldingen");
        let records = audited(AdminAction::KvkNumberApproved).await?;
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].vereniging_id, Some(a.id));
        assert_eq!(number_of(a.id).await?.as_deref(), Some("90000011"));
        assert_eq!(number_of(b.id).await?, None, "B's request still waits");
        let decided = a.id.scope(async || KvkNumberRequest::find_or_fail(first).await).await?;
        assert_eq!(decided.decision, Some(KvkNumberDecision::Approved));
        // A decided request leaves the queue and takes no second decision.
        app.post(format!("/admin/kvk-nummers/{first}/approval"))
            .with_cookies_from(&support)
            .await
            .assert_not_found();
        as_user(app.get(SETTINGS), a.id, &a.pen)
            .await
            .assert_inertia()
            .equals("kvk", "90000011")
            .equals("canAskKvk", false)
            .equals("kvkAsked", Value::Null);
        mailed(app, a.id, "Jullie KvK-nummer is goedgekeurd").await?;

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_team_rejects_a_kvk_number_with_a_reason(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_kvk_rejection", 4, &SIGN_IN, async |app| {
        let a = Cast::new(app, "A").await?;
        let b = Cast::new(app, "B").await?;
        let first = asked(app, &a, "90000013").await?;
        let other = asked(app, &b, "90000014").await?;

        let google = Google::new();
        let support = signed_in(app, &google, &SUPPORTER).await;
        for reason in [json!({}), json!({ "reason": "" }), json!({ "reason": "x".repeat(501) })] {
            app.post(format!("/admin/kvk-nummers/{first}/rejection"))
                .with_cookies_from(&support)
                .json(reason)
                .await
                .assert_invalid(&["reason"]);
        }
        app.post(format!("/admin/kvk-nummers/{first}/rejection"))
            .with_cookies_from(&support)
            .json(json!({ "reason": "Het nummer hoort bij een stichting." }))
            .await
            .assert_redirect_to("/admin/aanmeldingen");
        assert_eq!(audited(AdminAction::KvkNumberRejected).await?.len(), 1);
        assert_eq!(number_of(a.id).await?, None, "a rejection sets no number");
        let rejected = a.id.scope(async || KvkNumberRequest::find_or_fail(first).await).await?;
        assert_eq!(rejected.decision, Some(KvkNumberDecision::Rejected));
        assert_eq!(rejected.reason.as_deref(), Some("Het nummer hoort bij een stichting."));
        let still = b.id.scope(async || KvkNumberRequest::find_or_fail(other).await).await?;
        assert_eq!(still.decision, None, "B's request still waits");

        // A sees the reason and may ask for another number.
        as_user(app.get(SETTINGS), a.id, &a.pen)
            .await
            .assert_inertia()
            .equals("canAskKvk", true)
            .equals("kvkAsked", Value::Null)
            .equals("kvkRejected.number", "90000013")
            .equals("kvkRejected.reason", "Het nummer hoort bij een stichting.");
        as_user(app.get(SETTINGS), b.id, &b.pen)
            .await
            .assert_inertia()
            .equals("kvkRejected", Value::Null);
        mailed(app, a.id, "Het nummer hoort bij een stichting.").await?;
        asked(app, &a, "90000015").await?;

        Ok(())
    })
    .await
}

// NOTE: #573: one administration per KvK number; a number another administration took since the
// request shows as in use, and its approval is refused.
#[laravel::test]
async fn a_number_taken_since_the_request_is_never_approved(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_kvk_in_use", 4, &SIGN_IN, async |app| {
        let a = Cast::new(app, "A").await?;
        let b = Cast::new(app, "B").await?;
        let first = asked(app, &a, "90000016").await?;
        let second = asked(app, &b, "90000016").await?;

        let google = Google::new();
        let support = signed_in(app, &google, &SUPPORTER).await;
        app.post(format!("/admin/kvk-nummers/{first}/approval"))
            .with_cookies_from(&support)
            .await
            .assert_redirect_to("/admin/aanmeldingen");
        let page = app.get("/admin/aanmeldingen").with_cookies_from(&support).await;
        page.assert_ok()
            .assert_inertia()
            .equals("kvkRequests.0.id", second)
            .equals("kvkRequests.0.in_use", true);
        let refused = app
            .post(format!("/admin/kvk-nummers/{second}/approval"))
            .with_cookies_from(&support)
            .await;
        assert!(refused.status().is_server_error(), "{}", refused.status());
        assert_eq!(number_of(b.id).await?, None);
        assert_eq!(audited(AdminAction::KvkNumberApproved).await?.len(), 1);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_admin_user_reads_the_open_requests_through_its_view_only(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_kvk_reads", 4, &[], async |app| {
        let a = Cast::new(app, "A").await?;
        let waiting = asked(app, &a, "90000017").await?;
        let refused = db::using_connection(ADMIN_CONNECTION, async {
            db::query!("SELECT kvk_number FROM kvk_number_requests")
                .statement()
                .await
        })
        .await
        .unwrap_err();
        assert!(refused.to_string().contains("permission denied"), "{refused}");
        let listed = db::using_connection(ADMIN_CONNECTION, async {
            db::query!("SELECT id FROM admin_kvk_number_requests")
                .select_as::<i64>()
                .await
        })
        .await?;
        assert_eq!(listed, [waiting]);

        Ok(())
    })
    .await
}
