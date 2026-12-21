// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A signed-in user's own passkeys: adding and removing one after a fresh sign-in, the notice and
//! the audit record of each change.

use app::http::middleware::SignedIn;
use app::mail::{PasskeyChangedMail, PasskeyNotice};
use app::models::Locale;
use app::models::{AuditAction, AuditRecord, Passkey, PasskeyChange, Role, User, UserId, VerenigingId};
use laravel::mail;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use webauthn_rs::prelude::Webauthn;

use crate::database::with_own_database;
use crate::log::capture;
use crate::sign_in::{Authenticator, UP, UV, enrolled, invited, signed_in};
use crate::verenigingen::{give_role, member};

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
    let (vereniging, link) = invited(app, "Synthetica").await?;
    let (session, mut first) = enrolled(app, &link).await;
    let (_, confirm, add) = page(app, &session).await;
    first.counter = 2;
    let mut second = Authenticator::new();
    let body = json!({ "confirmation": first.get(&confirm, UP | UV), "credential": second.create(&add, UP | UV), "name": "Laptop" });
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
    signed_in(&app, "/sign-in/passkey", &second, UP | UV)
        .await
        .assert_authenticated();

    Ok(())
}

#[laravel::test]
async fn adding_a_passkey_without_a_fresh_sign_in_is_refused(app: Application) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica").await?;
    let (session, mut first) = enrolled(&app, &link).await;
    let queue = queue::fake();

    // No confirmation, a stranger's passkey, one without user verification, and an answer to a used
    // challenge.
    let (_, confirm, add) = page(&app, &session).await;
    let body = json!({ "credential": Authenticator::new().create(&add, UP | UV), "name": "Laptop" });
    refused(
        &app.post("/account/passkeys")
            .with_cookies_from(&session)
            .json(body)
            .await,
    );

    let (_, confirm2, add) = page(&app, &session).await;
    let stranger = Authenticator::new();
    let body = json!({ "confirmation": stranger.get(&confirm2, UP | UV), "credential": Authenticator::new().create(&add, UP | UV), "name": "Laptop" });
    refused(
        &app.post("/account/passkeys")
            .with_cookies_from(&session)
            .json(body)
            .await,
    );

    let (_, confirm3, add) = page(&app, &session).await;
    first.counter = 2;
    let body = json!({ "confirmation": first.get(&confirm3, UP), "credential": Authenticator::new().create(&add, UP | UV), "name": "Laptop" });
    refused(
        &app.post("/account/passkeys")
            .with_cookies_from(&session)
            .json(body)
            .await,
    );

    let (_, _, add) = page(&app, &session).await;
    let body = json!({ "confirmation": first.get(&confirm, UP | UV), "credential": Authenticator::new().create(&add, UP | UV), "name": "Laptop" });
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

// NOTE: WebAuthn Level 3, 5.1.3, and ASVS 5.0 7.5.1: the fresh sign-in and the new passkey take a
// click each, and the sign-in allows one passkey within the challenge lifetime.
#[laravel::test]
async fn a_fresh_sign_in_given_first_allows_one_passkey_within_ten_minutes(app: Application) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica").await?;
    let (session, mut first) = enrolled(&app, &link).await;

    let (_, confirm, _) = page(&app, &session).await;
    first.counter = 2;
    let confirmed = app
        .post("/account/passkeys/confirmation")
        .with_cookies_from(&session)
        .json(json!({ "confirmation": first.get(&confirm, UP | UV) }))
        .await;
    confirmed.assert_redirect_to("/account/passkeys");
    let (listed, _, add) = page(&app, &confirmed).await;
    assert_eq!(listed.assert_inertia().prop("confirmed"), Some(&json!(true)));
    let body = json!({ "credential": Authenticator::new().create(&add, UP | UV), "name": "Laptop" });
    let added = app
        .post("/account/passkeys")
        .with_cookies_from(&confirmed)
        .json(body)
        .await;
    added.assert_redirect_to("/account/passkeys");
    assert_eq!(count(vereniging, None).await?, 2);

    // Used once.
    let (listed, _, add) = page(&app, &added).await;
    assert_eq!(listed.assert_inertia().prop("confirmed"), Some(&json!(false)));
    let body = json!({ "credential": Authenticator::new().create(&add, UP | UV), "name": "Telefoon" });
    refused(&app.post("/account/passkeys").with_cookies_from(&added).json(body).await);

    // A stranger's passkey confirms nothing, and a confirmation lapses after ten minutes.
    let (_, confirm, _) = page(&app, &added).await;
    refused(
        &app.post("/account/passkeys/confirmation")
            .with_cookies_from(&added)
            .json(json!({ "confirmation": Authenticator::new().get(&confirm, UP | UV) }))
            .await,
    );
    let (_, confirm, _) = page(&app, &added).await;
    first.counter = 3;
    let again = app
        .post("/account/passkeys/confirmation")
        .with_cookies_from(&added)
        .json(json!({ "confirmation": first.get(&confirm, UP | UV) }))
        .await;
    let (_, _, add) = page(&app, &again).await;
    app.travel(10.minutes());
    let body = json!({ "credential": Authenticator::new().create(&add, UP | UV), "name": "Telefoon" });
    refused(&app.post("/account/passkeys").with_cookies_from(&again).json(body).await);
    assert_eq!(count(vereniging, None).await?, 2);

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
    signed_in(&app, "/sign-in/passkey", &first, UP | UV)
        .await
        .assert_guest();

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
    let (vereniging, link) = invited(&app, "Synthetica").await?;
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
    let (a, link_a) = invited(&app, "A").await?;
    let (_, link_b) = invited(&app, "B").await?;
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
                give_role(&pen, user.id, app::models::Grant::Bestuur).await?;
            }
            Role::propose_penningmeester(&b1, x.id).await?;
            Role::confirm_penningmeester(&b2, x.id).await?;
            Role::revoke(&pen, x.id).await?;

            Ok((b1, b2, x))
        })
        .await
}

// NOTE: ASVS 5.0 6.3.7, and decision 12 on #759: a change to the penningmeester's passkeys also
// reaches every current bestuurslid; a role that ended reaches nobody.
#[laravel::test]
async fn the_notice_goes_to_current_role_holders_only_one_mail_each_in_their_language(
    app: Application,
) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica").await?;
    // The first passkey makes the invited penningmeester one, who then invites the bestuur.
    let (session, mut first) = enrolled(&app, &link).await;
    let (b1, b2, x) = bestuur_and_a_former_penningmeester(vereniging).await?;
    vereniging
        .scope(async || b1.clone().choose_language(Locale::En).await)
        .await?;
    let (_, confirm, add) = page(&app, &session).await;
    first.counter = 2;
    let queue = queue::fake();
    let body = json!({ "confirmation": first.get(&confirm, UP | UV), "credential": Authenticator::new().create(&add, UP | UV), "name": "Laptop" });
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

// NOTE: decision 12 on #759 (2026-12-18): a change to the passkeys of anyone but a penningmeester
// mails only that person.
#[laravel::test]
async fn a_bestuurslids_passkey_change_mails_only_that_bestuurslid(app: Application) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica").await?;
    enrolled(&app, &link).await;
    let (b1, _, _) = bestuur_and_a_former_penningmeester(vereniging).await?;
    let webauthn = laravel::resolve::<Webauthn>().await?;
    let mut key = Authenticator::new();
    vereniging
        .scope(async || {
            let (options, state) = Passkey::start_enrolment(&webauthn, &b1).await?;
            let answer = key.create(&serde_json::to_value(&options)?, UP | UV);
            let credential = Passkey::verify(&webauthn, &serde_json::from_value(answer)?, &state)?;
            Passkey::enrol(&b1, &credential, "Telefoon").await.map(drop)
        })
        .await?;
    key.counter = 2;
    let session = signed_in(&app, "/sign-in/passkey", &key, UP | UV).await;
    let (_, confirm, add) = page(&app, &session).await;
    key.counter = 3;
    let queue = queue::fake();
    let body = json!({ "confirmation": key.get(&confirm, UP | UV), "credential": Authenticator::new().create(&add, UP | UV), "name": "Laptop" });
    app.post("/account/passkeys")
        .with_cookies_from(&session)
        .json(body)
        .await
        .assert_redirect_to("/account/passkeys");

    let recipients: Vec<UserId> = queue
        .pushed::<PasskeyNotice>()
        .iter()
        .map(|notice| notice.job().recipient)
        .collect();
    assert_eq!(
        recipients,
        vec![b1.id],
        "neither the penningmeester nor the bestuur hears of it"
    );

    Ok(())
}

// NOTE: ASVS 5.0 7.2.4: a new session id after the fresh sign-in, before the change.
#[laravel::test]
async fn a_fresh_sign_in_takes_a_new_session(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica").await?;
    let (session, mut first) = enrolled(&app, &link).await;
    let (_, confirm, add) = page(&app, &session).await;
    first.counter = 2;
    let body = json!({ "confirmation": first.get(&confirm, UP | UV), "credential": Authenticator::new().create(&add, UP | UV), "name": "Laptop" });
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
    let (_, link) = invited(&app, "Synthetica").await?;
    let (phone, mut first) = enrolled(&app, &link).await;
    first.counter = 2;
    let laptop = signed_in(&app, "/sign-in/passkey", &first, UP | UV).await;
    let (_, confirm, add) = page(&app, &laptop).await;
    first.counter = 3;
    let body = json!({ "confirmation": first.get(&confirm, UP | UV), "credential": Authenticator::new().create(&add, UP | UV), "name": "Laptop" });
    let added = app
        .post("/account/passkeys")
        .with_cookies_from(&laptop)
        .json(body)
        .await;
    let listed = crate::sign_in::follow(&app, &added).await;
    assert_eq!(listed.assert_inertia().page().flash["changed"], true);

    app.travel(1.seconds());
    let sessies = app.get("/account/sessies").with_cookies_from(&added).await;
    let confirm = sessies.assert_inertia().prop("confirm").cloned().expect("confirm");
    first.counter = 4;
    let ended = app
        .delete("/sessions/others")
        .with_cookies_from(&sessies)
        .from("/account/sessies")
        .json(json!({ "confirmation": first.get(&confirm, UP | UV) }))
        .await;
    ended.assert_redirect_to("/account/sessies").assert_authenticated();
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
    let (vereniging, link) = invited(&app, "Synthetica").await?;
    let (session, mut first) = enrolled(&app, &link).await;
    let (_, confirm, add) = page(&app, &session).await;
    first.counter = 2;

    app.travel(11.minutes());
    let body = json!({ "confirmation": first.get(&confirm, UP | UV), "credential": Authenticator::new().create(&add, UP | UV), "name": "Laptop" });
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
    let (vereniging, _) = invited(&app, "Synthetica").await?;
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

// NOTE: ASVS 5.0 16.3.1: a refused sign-in is logged with ids, never personal data.
#[laravel::test]
async fn a_refused_fresh_sign_in_is_logged_with_ids_only(app: Application) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica").await?;
    let (session, _) = enrolled(&app, &link).await;
    let (_, confirm, add) = page(&app, &session).await;
    let stranger = Authenticator::new();
    let body = json!({ "confirmation": stranger.get(&confirm, UP | UV), "credential": Authenticator::new().create(&add, UP | UV), "name": "Laptop" });
    let (written, response) = capture(app.post("/account/passkeys").with_cookies_from(&session).json(body)).await;
    refused(&response);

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

/// The name the passkeys page proposes for a new passkey, for a request with these headers.
async fn proposal(app: &Application, session: &TestResponse, headers: &[(&str, &str)]) -> Value {
    let mut request = app.get("/account/passkeys").with_cookies_from(session);
    for &(name, value) in headers {
        request = request.header(name, value);
    }

    request
        .await
        .assert_inertia()
        .prop("proposedName")
        .cloned()
        .expect("a proposal")
}

const SAFARI_IPHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";

#[laravel::test]
async fn the_page_proposes_a_name_from_the_platform(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica").await?;
    let (session, _) = enrolled(&app, &link).await;

    assert_eq!(
        proposal(&app, &session, &[("sec-ch-ua-platform", "\"macOS\"")]).await,
        "Mac"
    );
    assert_eq!(
        proposal(&app, &session, &[("sec-ch-ua-platform", "\"Windows\"")]).await,
        "Windows"
    );
    assert_eq!(
        proposal(&app, &session, &[("user-agent", SAFARI_IPHONE)]).await,
        "iPhone"
    );
    assert_eq!(proposal(&app, &session, &[]).await, "Passkey");

    Ok(())
}

fn names(page: &TestResponse) -> Vec<String> {
    page.assert_inertia()
        .prop("passkeys")
        .and_then(Value::as_array)
        .expect("passkeys")
        .iter()
        .filter_map(|passkey| passkey["name"].as_str().map(str::to_owned))
        .collect()
}

#[laravel::test]
async fn the_first_passkey_takes_the_name_proposed_at_enrolment(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica").await?;
    let invitation = app.get(&link).await;
    let options = invitation
        .assert_inertia()
        .component("Auth/Enrol")
        .prop("options")
        .cloned()
        .expect("options");
    let session = app
        .post("/passkeys")
        .with_cookies_from(&invitation)
        .header("user-agent", SAFARI_IPHONE)
        .json(Authenticator::new().create(&options, UP | UV))
        .await;

    let (listed, _, _) = page(&app, &session).await;
    assert_eq!(names(&listed), ["iPhone"]);

    Ok(())
}

#[laravel::test]
async fn a_new_passkey_keeps_the_name_the_user_chose(app: Application) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica").await?;
    let (session, mut first) = enrolled(&app, &link).await;

    let (_, confirm, add) = page(&app, &session).await;
    first.counter = 2;
    let long = "x".repeat(101);
    let body = json!({ "confirmation": first.get(&confirm, UP | UV), "credential": Authenticator::new().create(&add, UP | UV), "name": long });
    let refused_name = app
        .post("/account/passkeys")
        .with_cookies_from(&session)
        .json(body)
        .await;
    refused_name.assert_status(422);
    assert_eq!(refused_name.json()["errors"]["name"][0], "nameLength");
    assert_eq!(count(vereniging, None).await?, 1);

    let (_, confirm, add) = page(&app, &session).await;
    first.counter = 3;
    let body = json!({ "confirmation": first.get(&confirm, UP | UV), "credential": Authenticator::new().create(&add, UP | UV), "name": "Werklaptop" });
    let added = app
        .post("/account/passkeys")
        .with_cookies_from(&session)
        .json(body)
        .await;
    added.assert_redirect_to("/account/passkeys");
    let (listed, _, _) = page(&app, &added).await;
    assert_eq!(names(&listed), ["Passkey", "Werklaptop"]);

    // The name is stored encrypted.
    let stored = vereniging
        .scope(async || Passkey::query().pluck(Passkey::name).await)
        .await?;
    assert!(
        stored
            .iter()
            .all(|name| !name.windows(10).any(|bytes| bytes == b"Werklaptop"))
    );

    Ok(())
}

#[laravel::test]
async fn a_user_renames_only_an_own_passkey(app: Application) -> laravel::Result<()> {
    let (a, link_a) = invited(&app, "A").await?;
    let (_, link_b) = invited(&app, "B").await?;
    let (session_a, _) = enrolled(&app, &link_a).await;
    let (session_b, _) = enrolled(&app, &link_b).await;
    let (listed_a, _, _) = page(&app, &session_a).await;
    let own = ids(&listed_a)[0];

    app.put(format!("/account/passkeys/{own}"))
        .with_cookies_from(&session_a)
        .json(json!({ "name": "Sleutelbos" }))
        .await
        .assert_redirect_to("/account/passkeys");
    let (listed_a, _, _) = page(&app, &session_a).await;
    assert_eq!(names(&listed_a), ["Sleutelbos"]);

    let empty = app
        .put(format!("/account/passkeys/{own}"))
        .with_cookies_from(&session_a)
        .json(json!({ "name": "" }))
        .await;
    empty.assert_status(422);
    assert_eq!(empty.json()["errors"]["name"][0], "required");

    app.put(format!("/account/passkeys/{own}"))
        .with_cookies_from(&session_b)
        .json(json!({ "name": "Overgenomen" }))
        .await
        .assert_not_found();
    let (listed_a, _, _) = page(&app, &session_a).await;
    assert_eq!(names(&listed_a), ["Sleutelbos"]);
    assert_eq!(count(a, None).await?, 1);

    Ok(())
}
