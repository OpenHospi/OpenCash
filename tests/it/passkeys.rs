// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A signed-in user's own passkeys: adding and removing one after a fresh sign-in, the notice and
//! the audit record of each change.

use std::io::Write;
use std::sync::{Arc, Mutex};

use app::http::handlers::language::Locale;
use app::http::middleware::SignedIn;
use app::models::{
    AuditAction, AuditRecord, Passkey, PasskeyChange, PasskeyChangedMail, PasskeyNotice, Role, User, UserId,
    VerenigingId,
};
use laravel::mail;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::database::with_own_database;
use crate::sign_in::{Authenticator, UP, UV, enrolled, invited, signed_in};
use crate::verenigingen::member;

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
    let added = app
        .post("/account/passkeys")
        .with_cookies_from(&session)
        .json(body)
        .await;
    added.assert_redirect_to("/account/passkeys");

    Ok((vereniging, added, first, second))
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
    let session = app
        .delete(format!("/account/passkeys/{removed}"))
        .with_cookies_from(&session)
        .json(json!({ "confirmation": second.get(&confirm, UP | UV) }))
        .await;
    session.assert_redirect_to("/account/passkeys");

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

/// The bestuursleden `b1` and `b2`, and `x`, who was penningmeester and is no longer: two
/// bestuursleden appoint x, and the penningmeester revokes the role again.
async fn bestuur_and_a_former_penningmeester(vereniging: VerenigingId) -> laravel::Result<(User, User, User)> {
    vereniging
        .scope(async || {
            let pen = User::query().first_or_fail().await?;
            let b1 = member("b1").await?;
            let b2 = member("b2").await?;
            let x = member("x").await?;
            for user in [&b1, &b2, &x] {
                Role::grant(&pen, user.id, app::models::Grant::Bestuur).await?;
            }
            Role::propose_penningmeester(&b1, x.id).await?;
            Role::confirm_penningmeester(&b2, x.id).await?;
            Role::revoke(&pen, x.id).await?;

            Ok((b1, b2, x))
        })
        .await
}

// NOTE: ASVS 5.0 6.3.7, and the decision on #288: a change to the penningmeester's passkeys also
// reaches every current bestuurslid; a role that ended reaches nobody.
#[laravel::test]
async fn the_notice_goes_to_current_role_holders_only_one_mail_each_in_their_language(
    app: Application,
) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica", "synthetica").await?;
    let (b1, b2, x) = bestuur_and_a_former_penningmeester(vereniging).await?;
    vereniging
        .scope(async || b1.clone().choose_language(Locale::En).await)
        .await?;
    let (session, mut first) = enrolled(&app, &link).await;
    let (_, confirm, add) = page(&app, &session).await;
    first.counter = 2;
    let queue = queue::fake();
    let body = json!({ "confirmation": first.get(&confirm, UP | UV), "credential": Authenticator::new().create(&add, UP | UV) });
    app.post("/account/passkeys")
        .with_cookies_from(&session)
        .json(body)
        .await
        .assert_redirect_to("/account/passkeys");

    let pushed = queue.pushed::<PasskeyNotice>();
    let sorted = |users: &[UserId]| {
        let mut ids: Vec<i64> = users.iter().copied().map(i64::from).collect();
        ids.sort_unstable();
        ids
    };
    let recipients = sorted(&pushed.iter().map(|notice| notice.job().recipient).collect::<Vec<_>>());
    let expected = sorted(&[pushed[0].job().user, b1.id, b2.id]);
    assert_eq!(recipients, expected, "the former penningmeester {} is left out", x.id);

    let mail = mail::fake();
    for notice in &pushed {
        app.job(PasskeyNotice { ..*notice.job() }).await.assert_succeeded();
    }
    mail.assert_sent_times::<PasskeyChangedMail>(3);
    mail.assert_sent_to::<PasskeyChangedMail>("pen@example.test");
    mail.assert_sent_where::<PasskeyChangedMail>(|sent| {
        sent.has_to("b1@example.test") && sent.text().unwrap_or_default().contains("Passkey added")
    });
    mail.assert_sent_where::<PasskeyChangedMail>(|sent| {
        sent.has_to("b2@example.test") && sent.text().unwrap_or_default().contains("Passkey toegevoegd")
    });
    assert!(
        !mail
            .sent::<PasskeyChangedMail>()
            .iter()
            .any(|sent| sent.has_to("x@example.test"))
    );

    Ok(())
}

// NOTE: ASVS 5.0 7.2.4: a new session id after the fresh sign-in, before the change.
#[laravel::test]
async fn a_fresh_sign_in_takes_a_new_session(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica", "synthetica").await?;
    let (session, mut first) = enrolled(&app, &link).await;
    let (_, confirm, add) = page(&app, &session).await;
    first.counter = 2;
    let body = json!({ "confirmation": first.get(&confirm, UP | UV), "credential": Authenticator::new().create(&add, UP | UV) });
    let added = app
        .post("/account/passkeys")
        .with_cookies_from(&session)
        .json(body)
        .await;

    added.assert_redirect_to("/account/passkeys").assert_authenticated();
    app.get("/home")
        .with_cookies_from(&session)
        .await
        .assert_redirect_to("/sign-in");

    Ok(())
}

// NOTE: ASVS 5.0 7.4.3: after a change to a factor the user may end the other sessions and stays.
#[laravel::test]
async fn after_a_change_the_user_ends_the_other_sessions_and_stays(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica", "synthetica").await?;
    let (phone, mut first) = enrolled(&app, &link).await;
    first.counter = 2;
    let laptop = signed_in(&app, "/v/synthetica", &first, UP | UV).await;
    let (_, confirm, add) = page(&app, &laptop).await;
    first.counter = 3;
    let body = json!({ "confirmation": first.get(&confirm, UP | UV), "credential": Authenticator::new().create(&add, UP | UV) });
    let added = app
        .post("/account/passkeys")
        .with_cookies_from(&laptop)
        .json(body)
        .await;
    let listed = crate::sign_in::follow(&app, &added).await;
    assert_eq!(listed.assert_inertia().page().flash["changed"], true);

    app.travel(1.seconds());
    let ended = app
        .delete("/sessions/others")
        .with_cookies_from(&added)
        .from("/account/passkeys")
        .await;
    ended.assert_redirect_to("/account/passkeys").assert_authenticated();
    app.get("/home").with_cookies_from(&ended).await.assert_ok();
    app.get("/home")
        .with_cookies_from(&phone)
        .await
        .assert_redirect_to("/sign-in");

    Ok(())
}

// NOTE: WebAuthn Level 3, 13.4.3: a challenge lives 10 minutes.
#[laravel::test]
async fn an_old_challenge_is_refused(app: Application) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica", "synthetica").await?;
    let (session, mut first) = enrolled(&app, &link).await;
    let (_, confirm, add) = page(&app, &session).await;
    first.counter = 2;

    app.travel(11.minutes());
    let body = json!({ "confirmation": first.get(&confirm, UP | UV), "credential": Authenticator::new().create(&add, UP | UV) });
    refused(
        &app.post("/account/passkeys")
            .with_cookies_from(&session)
            .json(body)
            .await,
    );
    assert_eq!(count(vereniging, None).await?, 1);

    Ok(())
}

#[laravel::test]
async fn the_page_opens_for_a_user_without_a_passkey(app: Application) -> laravel::Result<()> {
    let (vereniging, _) = invited(&app, "Synthetica", "synthetica").await?;
    let user = vereniging.scope(async || member("lid").await).await?;
    let now = laravel::now().timestamp();
    let signed_in = SignedIn {
        vereniging,
        at: now,
        seen: now,
    };

    let page = app
        .get("/account/passkeys")
        .acting_as(&user)
        .with_session(json!({ "signed_in": signed_in }))
        .await;
    let props = page.assert_inertia().component("Account/Passkeys").page().props.clone();
    assert!(props["confirm"].is_null());
    assert_eq!(props["passkeys"], json!([]));

    Ok(())
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("the log lock").extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

// NOTE: ASVS 5.0 16.3.1: a refused sign-in is logged with ids, never personal data.
#[laravel::test]
async fn a_refused_fresh_sign_in_is_logged_with_ids_only(app: Application) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica", "synthetica").await?;
    let (session, _) = enrolled(&app, &link).await;
    let (_, confirm, add) = page(&app, &session).await;
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let dispatch = tracing::Dispatch::new(subscriber);
    let _default = tracing::dispatcher::set_default(&dispatch);
    tracing::callsite::rebuild_interest_cache();

    let stranger = Authenticator::new();
    let body = json!({ "confirmation": stranger.get(&confirm, UP | UV), "credential": Authenticator::new().create(&add, UP | UV) });
    let response = app
        .post("/account/passkeys")
        .with_cookies_from(&session)
        .json(body)
        .await;
    refused(&response);

    let written = String::from_utf8(log.0.lock().expect("the log lock").clone()).expect("UTF-8");
    let line = written
        .lines()
        .find(|line| line.contains("a fresh passkey sign-in was refused"))
        .expect("the refusal is logged");
    let request = response.header("x-request-id").expect("a request id");
    assert!(line.contains(&format!("vereniging={vereniging}")), "{line}");
    assert!(line.contains(&format!("request={request}")), "{line}");
    assert!(!line.contains("pen@example.test") && !line.contains("Pen "), "{line}");

    Ok(())
}

// NOTE: laravel-rust 0.4 cache.md, "The database store": with the database cache, as in production,
// the count of a refused request stays although the request's transaction rolls back.
#[laravel::test]
async fn refused_changes_count_toward_the_limit_with_the_database_cache(app: Application) -> laravel::Result<()> {
    let envs = [("CACHE_STORE", "database"), ("SIGN_IN_LIMIT_PER_ADDRESS", "2")];
    with_own_database(&app, "refused_changes_count", 4, &envs, async |own| {
        let vereniging: VerenigingId = serde_json::from_str("1")?;
        let pen = vereniging.scope(async || User::query().first_or_fail().await).await?;
        let now = laravel::now().timestamp();
        let signed_in = SignedIn {
            vereniging,
            at: now,
            seen: now,
        };
        let refused_removal = async || {
            own.delete("/account/passkeys/1")
                .acting_as(&pen)
                .with_session(json!({ "signed_in": signed_in }))
                .json(json!({}))
                .await
        };

        for _ in 0..2 {
            refused(&refused_removal().await);
        }
        refused_removal().await.assert_status(429);

        Ok(())
    })
    .await
}
