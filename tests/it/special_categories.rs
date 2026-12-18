// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Whether membership reveals a special category, and the ground of AVG art. 9 lid 2 that
//! invitations wait for (#607).

use app::models::{Art9Ground, AuditAction, AuditRecord, SpecialCategories, Vereniging, VerenigingId};
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::roles::{Cast, as_user};

const USERS: &str = "/settings/users";
const ANSWER: &str = "/settings/bijzondere-gegevens";
const GROUND: &str = "/settings/bijzondere-gegevens/grondslag";

async fn answer(app: &Application, cast: &Cast, on: bool) -> TestResponse {
    as_user(
        app.put(ANSWER).from(USERS).json(json!({ "on": on })),
        cast.id,
        &cast.pen,
    )
    .await
}

async fn invite(app: &Application, cast: &Cast, email: &str) -> TestResponse {
    as_user(
        app.post(USERS)
            .from(USERS)
            .form([("name", "Noor Nieuw"), ("email", email), ("kind", "bestuur")]),
        cast.id,
        &cast.pen,
    )
    .await
}

async fn read(vereniging: VerenigingId) -> laravel::Result<SpecialCategories> {
    vereniging.scope(async || Vereniging::art9(vereniging).await).await
}

async fn audited(vereniging: VerenigingId, action: AuditAction) -> laravel::Result<u64> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(action))
                .count()
                .await
        })
        .await
}

// NOTE: AVG art. 9 lid 1 and lid 2; #607: a flagged vereniging invites nobody before its ground is
// recorded, and invites again once it is.
#[laravel::test]
async fn invitations_wait_for_the_recorded_ground(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    invite(&app, &cast, "sam@example.test").await.assert_redirect_to(USERS);
    answer(&app, &cast, true).await.assert_redirect_to(USERS);
    assert_eq!(audited(cast.id, AuditAction::SpecialCategoriesAnswered).await?, 1);
    let sam = cast
        .id
        .scope(async || {
            let index = app::models::User::index_of_email(cast.id, "sam@example.test").await?;
            app::models::User::query()
                .filter(app::models::User::email_index.eq(index))
                .first_or_fail()
                .await
        })
        .await?;

    invite(&app, &cast, "noor@example.test")
        .await
        .assert_invalid_messages(&[("email", "art9Ground")]);
    as_user(
        app.post(format!("{USERS}/{}/invitation", sam.id)).from(USERS),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_invalid_messages(&[("role", "art9Ground")]);
    as_user(app.get(USERS), cast.id, &cast.pen)
        .await
        .assert_inertia()
        .equals("specialCategories.invitationsWait", true);

    as_user(
        app.post(GROUND).from(USERS).json(json!({ "ground": "vereniging" })),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect_to(USERS);
    let recorded = read(cast.id).await?;
    assert_eq!(recorded.ground, Some(Art9Ground::Vereniging));
    assert_eq!(recorded.recorded_by, Some(cast.pen.id));
    assert!(recorded.recorded_at.is_some());
    assert_eq!(audited(cast.id, AuditAction::Art9GroundRecorded).await?, 1);
    invite(&app, &cast, "noor@example.test").await.assert_redirect_to(USERS);

    let page = as_user(app.get(USERS), cast.id, &cast.pen).await;
    page.assert_inertia()
        .equals("specialCategories.invitationsWait", false)
        .equals("specialCategories.ground", "vereniging")
        .equals("specialCategories.recordedBy", "Pen");

    Ok(())
}

#[laravel::test]
async fn an_unflagged_vereniging_invites_without_a_ground(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    invite(&app, &cast, "noor@example.test").await.assert_redirect_to(USERS);
    answer(&app, &cast, true).await.assert_redirect_to(USERS);
    answer(&app, &cast, false).await.assert_redirect_to(USERS);
    invite(&app, &cast, "sam@example.test").await.assert_redirect_to(USERS);

    Ok(())
}

#[laravel::test]
async fn the_ground_is_one_the_law_names(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    for body in [json!({}), json!({ "ground": "gerechtvaardigd_belang" })] {
        as_user(app.post(GROUND).from(USERS).json(body), cast.id, &cast.pen)
            .await
            .assert_invalid(&["ground"]);
    }
    assert_eq!(read(cast.id).await?.ground, None);

    Ok(())
}

// NOTE: #607: a bestuurslid records the ground; the kascommissie, the aspirant-penningmeester and a
// member answer nothing and record nothing.
#[laravel::test]
async fn only_the_bestuur_answers_and_records(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    as_user(
        app.put(ANSWER).from(USERS).json(json!({ "on": true })),
        cast.id,
        &cast.bestuurslid,
    )
    .await
    .assert_redirect_to(USERS);
    for user in [&cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(app.put(ANSWER).json(json!({ "on": false })), cast.id, user)
            .await
            .assert_forbidden();
        as_user(app.post(GROUND).json(json!({ "ground": "consent" })), cast.id, user)
            .await
            .assert_forbidden();
    }
    let answer = read(cast.id).await?;
    assert!(answer.on);
    assert_eq!(answer.ground, None);
    as_user(
        app.post(GROUND).from(USERS).json(json!({ "ground": "consent" })),
        cast.id,
        &cast.bestuurslid,
    )
    .await
    .assert_redirect_to(USERS);
    assert_eq!(read(cast.id).await?.recorded_by, Some(cast.bestuurslid.id));

    Ok(())
}

// NOTE: tenant isolation: the answer and the ground change only the own vereniging.
#[laravel::test]
async fn the_answer_stays_in_its_own_vereniging(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let a = Cast::new(&app, "A").await?;
    let b = Cast::new(&app, "B").await?;
    answer(&app, &a, true).await.assert_redirect_to(USERS);
    assert!(!read(b.id).await?.on);
    invite(&app, &b, "noor@example.test").await.assert_redirect_to(USERS);

    Ok(())
}
