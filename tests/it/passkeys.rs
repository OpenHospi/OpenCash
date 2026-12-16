// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A signed-in user's own passkeys: adding and removing one after a fresh sign-in, the notice and
//! the audit record of each change.

use app::models::{AuditAction, AuditRecord, Passkey, PasskeyChange, PasskeyChangedMail, PasskeyNotice, VerenigingId};
use laravel::mail;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::sign_in::{Authenticator, UP, UV, enrolled, invited, signed_in};

/// Opens the passkeys page of a session and returns it with its two challenges.
async fn page(app: &Application, session: &TestResponse) -> (TestResponse, Value, Value) {
    let page = app.get("/account/passkeys").with_cookies_from(session).await;
    let props = page.assert_inertia().component("Account/Passkeys").page().props.clone();

    (page, props["confirm"].clone(), props["add"].clone())
}

fn ids(page: &TestResponse) -> Vec<i64> {
    page.assert_inertia()
        .prop("passkeys")
        .and_then(Value::as_array)
        .expect("passkeys")
        .iter()
        .filter_map(|passkey| passkey["id"].as_i64())
        .collect()
}

async fn count(vereniging: VerenigingId, action: Option<AuditAction>) -> laravel::Result<u64> {
    vereniging
        .scope(async || match action {
            Some(action) => {
                AuditRecord::query()
                    .filter(AuditRecord::action.eq(action))
                    .count()
                    .await
            }
            None => Passkey::query().count().await,
        })
        .await
}

/// Signs in an invited penningmeester and adds a second passkey; returns the session and both keys.
async fn with_two(app: &Application) -> laravel::Result<(VerenigingId, TestResponse, Authenticator, Authenticator)> {
    let (vereniging, link) = invited(app, "Synthetica", "synthetica").await?;
    let (session, mut first) = enrolled(app, &link).await;
    let (_, confirm, add) = page(app, &session).await;
    first.counter = 2;
    let mut second = Authenticator::new();
    let body = json!({ "confirmation": first.get(&confirm, UP | UV), "credential": second.create(&add, UP | UV) });
    app.post("/account/passkeys")
        .with_cookies_from(&session)
        .json(body)
        .await
        .assert_redirect_to("/account/passkeys");

    Ok((vereniging, session, first, second))
}

// NOTE: ASVS 5.0 7.5.1 and 6.3.7: a new passkey asks a fresh sign-in, is notified and audited.
#[laravel::test]
async fn a_user_adds_a_second_passkey_after_a_fresh_sign_in(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let (vereniging, session, _, mut second) = with_two(&app).await?;

    assert_eq!(count(vereniging, None).await?, 2);
    assert_eq!(count(vereniging, Some(AuditAction::PasskeyAdded)).await?, 2);
    let pushed = queue.pushed::<PasskeyNotice>();
    assert_eq!(pushed.len(), 1);
    assert_eq!(pushed[0].job().change, PasskeyChange::Added);

    let (listed, _, add) = page(&app, &session).await;
    assert_eq!(ids(&listed).len(), 2);
    let excluded = add["publicKey"]["excludeCredentials"].as_array().map_or(0, Vec::len);
    assert_eq!(excluded, 2, "an authenticator holds one passkey per account");
    second.counter = 2;
    signed_in(&app, "/v/synthetica", &second, UP | UV)
        .await
        .assert_authenticated();

    Ok(())
}

#[laravel::test]
async fn adding_a_passkey_without_a_fresh_sign_in_is_refused(app: Application) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica", "synthetica").await?;
    let (session, mut first) = enrolled(&app, &link).await;
    let queue = queue::fake();

    // No confirmation, a stranger's passkey, one without user verification, and an answer to a used
    // challenge.
    let (_, confirm, add) = page(&app, &session).await;
    let body = json!({ "credential": Authenticator::new().create(&add, UP | UV) });
    refused(
        &app.post("/account/passkeys")
            .with_cookies_from(&session)
            .json(body)
            .await,
    );

    let (_, confirm2, add) = page(&app, &session).await;
    let stranger = Authenticator::new();
    let body = json!({ "confirmation": stranger.get(&confirm2, UP | UV), "credential": Authenticator::new().create(&add, UP | UV) });
    refused(
        &app.post("/account/passkeys")
            .with_cookies_from(&session)
            .json(body)
            .await,
    );

    let (_, confirm3, add) = page(&app, &session).await;
    first.counter = 2;
    let body =
        json!({ "confirmation": first.get(&confirm3, UP), "credential": Authenticator::new().create(&add, UP | UV) });
    refused(
        &app.post("/account/passkeys")
            .with_cookies_from(&session)
            .json(body)
            .await,
    );

    let (_, _, add) = page(&app, &session).await;
    let body = json!({ "confirmation": first.get(&confirm, UP | UV), "credential": Authenticator::new().create(&add, UP | UV) });
    refused(
        &app.post("/account/passkeys")
            .with_cookies_from(&session)
            .json(body)
            .await,
    );

    assert_eq!(count(vereniging, None).await?, 1);
    assert!(queue.pushed::<PasskeyNotice>().is_empty());

    Ok(())
}

fn refused(response: &TestResponse) {
    response.assert_status(422);
}

// NOTE: ASVS 5.0 7.5.1, 6.3.7 and 6.5.6: a passkey is revocable after a fresh sign-in, notified and audited.
#[laravel::test]
async fn a_user_removes_a_passkey_after_a_fresh_sign_in(app: Application) -> laravel::Result<()> {
    let (vereniging, session, mut first, mut second) = with_two(&app).await?;
    let queue = queue::fake();

    let (listed, confirm, _) = page(&app, &session).await;
    let removed = ids(&listed)[0];
    second.counter = 2;
    app.delete(format!("/account/passkeys/{removed}"))
        .with_cookies_from(&session)
        .json(json!({ "confirmation": second.get(&confirm, UP | UV) }))
        .await
        .assert_redirect_to("/account/passkeys");

    assert_eq!(count(vereniging, None).await?, 1);
    assert_eq!(count(vereniging, Some(AuditAction::PasskeyRemoved)).await?, 1);
    let pushed = queue.pushed::<PasskeyNotice>();
    assert_eq!(pushed.len(), 1);
    assert_eq!(pushed[0].job().change, PasskeyChange::Removed);
    first.counter = 3;
    signed_in(&app, "/v/synthetica", &first, UP | UV).await.assert_guest();

    // Without a fresh sign-in nothing is removed.
    let (listed, _, _) = page(&app, &session).await;
    refused(
        &app.delete(format!("/account/passkeys/{}", ids(&listed)[0]))
            .with_cookies_from(&session)
            .json(json!({}))
            .await,
    );
    assert_eq!(count(vereniging, None).await?, 1);

    Ok(())
}

#[laravel::test]
async fn the_only_passkey_cannot_be_removed(app: Application) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica", "synthetica").await?;
    let (session, mut passkey) = enrolled(&app, &link).await;

    let (listed, confirm, _) = page(&app, &session).await;
    passkey.counter = 2;
    let response = app
        .delete(format!("/account/passkeys/{}", ids(&listed)[0]))
        .with_cookies_from(&session)
        .json(json!({ "confirmation": passkey.get(&confirm, UP | UV) }))
        .await;
    response.assert_status(422);
    assert_eq!(response.json()["errors"]["credential"][0], "lastPasskey");
    assert_eq!(count(vereniging, None).await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_user_reaches_no_passkey_of_another_vereniging(app: Application) -> laravel::Result<()> {
    let (a, link_a) = invited(&app, "A", "a").await?;
    let (_, link_b) = invited(&app, "B", "b").await?;
    let (session_a, _) = enrolled(&app, &link_a).await;
    let (session_b, mut key_b) = enrolled(&app, &link_b).await;
    let (listed_a, _, _) = page(&app, &session_a).await;
    let (listed_b, confirm_b, _) = page(&app, &session_b).await;
    assert_eq!(ids(&listed_b).len(), 1, "B lists only its own passkey");

    // B signs in afresh and names A's passkey, which B cannot find.
    key_b.counter = 2;
    app.delete(format!("/account/passkeys/{}", ids(&listed_a)[0]))
        .with_cookies_from(&session_b)
        .json(json!({ "confirmation": key_b.get(&confirm_b, UP | UV) }))
        .await
        .assert_not_found();
    assert_eq!(count(a, None).await?, 1);

    app.get("/account/passkeys").await.assert_redirect_to("/sign-in");
    app.post("/account/passkeys").json(json!({})).await.assert_guest();

    Ok(())
}

#[laravel::test]
async fn the_notice_goes_to_the_user_with_ids_on_the_queue(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    with_two(&app).await?;
    let pushed = queue.pushed::<PasskeyNotice>();
    let payload = format!("{:?}", pushed[0].job());
    assert!(
        !payload.contains("pen@example.test") && !payload.contains("Pen"),
        "{payload}"
    );

    let mail = mail::fake();
    let job = pushed[0].job();
    app.job(PasskeyNotice { ..*job }).await.assert_succeeded();
    mail.assert_sent_where::<PasskeyChangedMail>(|sent| {
        let text = sent.text().unwrap_or_default();
        sent.has_to("pen@example.test") && text.contains("Pen") && text.contains("Synthetica")
    });

    Ok(())
}
