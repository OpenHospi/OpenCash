// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Mijn account, Profiel: the user's own name, and a new e-mail address that a fresh sign-in asks
//! and a link to that address confirms.

use app::mail::{EmailConfirmation, EmailConfirmationMail, PasskeyChangedMail, RecoveryCodeMail};
use app::models::{AuditAction, AuditRecord, User, VerenigingId};
use laravel::mail::{self, MailFake};
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::sign_in::{Authenticator, UP, UV, app_url, enrolled, follow, invited};

const PROFILE: &str = "/account/profiel";

/// Enrols the penningmeester of a new vereniging; returns the vereniging, the session, the
/// recovery codes and the passkey.
async fn penningmeester(
    app: &Application,
) -> laravel::Result<(VerenigingId, TestResponse, Vec<String>, Authenticator)> {
    let (vereniging, link) = invited(app, "Synthetica").await?;
    let (session, passkey) = enrolled(app, &link).await;
    let codes = follow(app, &session)
        .await
        .assert_inertia()
        .prop("codes")
        .and_then(Value::as_array)
        .expect("codes")
        .iter()
        .filter_map(|code| code.as_str().map(str::to_owned))
        .collect();

    Ok((vereniging, session, codes, passkey))
}

async fn the_user(vereniging: VerenigingId) -> laravel::Result<User> {
    vereniging
        .scope(async || User::query().order_by(User::id.asc()).first_or_fail().await)
        .await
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

/// Asks `email` with a fresh passkey sign-in and returns the response.
async fn ask(app: &Application, session: &TestResponse, passkey: &mut Authenticator, email: &str) -> TestResponse {
    let page = app.get(PROFILE).with_cookies_from(session).await;
    let confirm = page.assert_inertia().prop("confirm").cloned().expect("confirm");
    passkey.counter += 1;
    app.post("/account/e-mail")
        .with_cookies_from(&page)
        .json(json!({ "email": email, "confirmation": passkey.get(&confirm, UP | UV) }))
        .await
}

/// Runs the queued confirmation mail and returns the path of its link.
async fn link(app: &Application, queue: &queue::QueueFake, mail: &MailFake) -> String {
    let pushed = queue.pushed::<EmailConfirmation>();
    let job = pushed.last().expect("a confirmation").job();
    app.job(EmailConfirmation { ..*job }).await.assert_succeeded();
    let sent = mail.sent::<EmailConfirmationMail>();
    let last = sent.last().expect("a confirmation mail");
    let link = last.mailable().link().trim_start_matches(&app_url()).to_owned();
    assert!(last.text().unwrap_or_default().contains(last.mailable().link()));

    link
}

#[laravel::test]
async fn a_user_changes_the_own_name(app: Application) -> laravel::Result<()> {
    let (vereniging, session, _, _) = penningmeester(&app).await?;
    let page = app.get(PROFILE).with_cookies_from(&session).await;
    page.assert_inertia()
        .component("Account/Profiel")
        .equals("name", "Pen")
        .equals("email", "pen@example.test")
        .equals("synced", false);

    let renamed = app
        .put(PROFILE)
        .with_cookies_from(&page)
        .json(json!({ "name": "  Pen Synthetisch " }))
        .await;
    renamed.assert_redirect_to(PROFILE);
    follow(&app, &renamed)
        .await
        .assert_inertia()
        .equals("name", "Pen Synthetisch")
        .flash("renamed", true);
    assert_eq!(audited(vereniging, AuditAction::NameChanged).await?, 1);

    app.put(PROFILE)
        .with_cookies_from(&page)
        .json(json!({ "name": "" }))
        .await
        .assert_invalid(&["name"]);
    app.put(PROFILE)
        .with_cookies_from(&page)
        .json(json!({ "name": "x".repeat(201) }))
        .await
        .assert_invalid(&["name"]);
    assert_eq!(audited(vereniging, AuditAction::NameChanged).await?, 1);

    Ok(())
}

// NOTE: ASVS 5.0 7.5.1, 6.3.7 and 6.4.1; decision on #1091 (2026-12-20): a new address asks a fresh
// sign-in, counts once its link is opened, and the old address hears of it.
#[laravel::test]
async fn a_new_address_counts_once_its_link_is_confirmed(app: Application) -> laravel::Result<()> {
    let (vereniging, session, codes, mut passkey) = penningmeester(&app).await?;
    let queue = queue::fake();
    let mail = mail::fake();

    let asked = ask(&app, &session, &mut passkey, "Sam@Example.test").await;
    asked.assert_redirect_to(PROFILE);
    follow(&app, &asked)
        .await
        .assert_inertia()
        .equals("email", "pen@example.test")
        .equals("pendingEmail", "Sam@Example.test");
    let payload = format!("{:?}", queue.pushed::<EmailConfirmation>()[0].job());
    assert!(!payload.contains("example.test"), "{payload}");
    let link = link(&app, &queue, &mail).await;
    mail.assert_sent_to::<EmailConfirmationMail>("Sam@Example.test");
    assert_eq!(audited(vereniging, AuditAction::EmailChangeAsked).await?, 1);

    // Opening the link, as a mail scanner does, changes nothing; the button does.
    let page = app.get(&link).await;
    page.assert_inertia()
        .component("Account/EmailConfirmation")
        .equals("email", "Sam@Example.test");
    assert_eq!(the_user(vereniging).await?.person().await?.email, "pen@example.test");
    let confirmed = app.post(&link).with_cookies_from(&page).from(&link).await;
    confirmed.assert_redirect_to(&link);
    follow(&app, &confirmed)
        .await
        .assert_inertia()
        .component("Account/EmailConfirmation")
        .equals("email", Value::Null);

    let user = the_user(vereniging).await?;
    assert_eq!(user.person().await?.email, "Sam@Example.test");
    assert!(user.pending_email.is_none() && user.pending_email_at.is_none());
    assert_eq!(
        user.sign_in_index,
        Some(app::encryption::sign_in_index("sam@example.test").await?)
    );
    mail.assert_sent_to::<PasskeyChangedMail>("pen@example.test");
    assert_eq!(audited(vereniging, AuditAction::EmailChanged).await?, 1);

    // The link works once.
    app.post(&link).await.assert_status(410);

    // Recovery now finds the account by the new address only.
    for (email, sent) in [("pen@example.test", 0), ("sam@example.test", 1)] {
        let start = app.get("/recovery").await;
        app.post("/recovery")
            .with_cookies_from(&start)
            .form([("email", email), ("code", codes[0].as_str())])
            .await;
        assert_eq!(mail.queued::<RecoveryCodeMail>().len(), sent, "{email}");
    }

    Ok(())
}

#[laravel::test]
async fn a_new_address_needs_a_fresh_passkey_sign_in(app: Application) -> laravel::Result<()> {
    let (vereniging, session, _, mut passkey) = penningmeester(&app).await?;
    let queue = queue::fake();

    let page = app.get(PROFILE).with_cookies_from(&session).await;
    let confirm = page.assert_inertia().prop("confirm").cloned().expect("confirm");
    app.post("/account/e-mail")
        .with_cookies_from(&page)
        .json(json!({ "email": "sam@example.test" }))
        .await
        .assert_status(422);
    // Without user verification, or from another authenticator, the answer is refused.
    passkey.counter += 1;
    let page = app.get(PROFILE).with_cookies_from(&session).await;
    let confirm_again = page.assert_inertia().prop("confirm").cloned().expect("confirm");
    assert_ne!(confirm, confirm_again);
    app.post("/account/e-mail")
        .with_cookies_from(&page)
        .json(json!({ "email": "sam@example.test", "confirmation": passkey.get(&confirm_again, UP) }))
        .await
        .assert_status(422);
    let page = app.get(PROFILE).with_cookies_from(&session).await;
    let confirm = page.assert_inertia().prop("confirm").cloned().expect("confirm");
    app.post("/account/e-mail")
        .with_cookies_from(&page)
        .json(json!({ "email": "sam@example.test", "confirmation": Authenticator::new().get(&confirm, UP | UV) }))
        .await
        .assert_status(422);
    // The current address and an invalid one are refused before the sign-in counts.
    ask(&app, &session, &mut passkey, "PEN@example.test")
        .await
        .assert_invalid(&["email"]);
    ask(&app, &session, &mut passkey, "not an address")
        .await
        .assert_invalid(&["email"]);

    assert!(queue.pushed::<EmailConfirmation>().is_empty());
    assert!(the_user(vereniging).await?.pending_email.is_none());

    Ok(())
}

#[laravel::test]
async fn a_later_request_or_a_day_voids_the_link(app: Application) -> laravel::Result<()> {
    let (vereniging, session, _, mut passkey) = penningmeester(&app).await?;
    let queue = queue::fake();
    let mail = mail::fake();

    let asked = ask(&app, &session, &mut passkey, "first@example.test").await;
    asked.assert_redirect_to(PROFILE);
    let first = link(&app, &queue, &mail).await;
    app.travel(1.seconds());
    // The request renewed the session id, so the next one goes on from its cookie.
    ask(&app, &asked, &mut passkey, "second@example.test")
        .await
        .assert_redirect_to(PROFILE);
    let second = link(&app, &queue, &mail).await;

    app.get(&first).await.assert_status(410);
    app.post(&first).await.assert_status(410);
    // The first job, run late, mails nothing for an address no longer asked.
    let pushed = queue.pushed::<EmailConfirmation>();
    app.job(EmailConfirmation { ..*pushed[0].job() })
        .await
        .assert_succeeded();
    assert_eq!(mail.sent::<EmailConfirmationMail>().len(), 2);

    // After 24 hours the signature has expired.
    app.travel(24.hours());
    app.travel(1.minutes());
    app.get(&second).await.assert_status(403);
    app.post(&second).await.assert_status(403);
    assert_eq!(the_user(vereniging).await?.person().await?.email, "pen@example.test");

    Ok(())
}

#[laravel::test]
async fn an_address_of_another_account_of_the_vereniging_is_refused_at_the_link(
    app: Application,
) -> laravel::Result<()> {
    let (vereniging, session, _, mut passkey) = penningmeester(&app).await?;
    let queue = queue::fake();
    let mail = mail::fake();

    ask(&app, &session, &mut passkey, "lid@example.test")
        .await
        .assert_redirect_to(PROFILE);
    let link = link(&app, &queue, &mail).await;
    vereniging
        .scope(async || User::register(vereniging, "Lid", "lid@example.test").await.map(drop))
        .await?;

    let page = app.get(&link).await;
    app.post(&link)
        .with_cookies_from(&page)
        .from(&link)
        .await
        .assert_invalid(&["email"]);
    assert_eq!(the_user(vereniging).await?.person().await?.email, "pen@example.test");
    mail.assert_not_sent::<PasskeyChangedMail>();

    Ok(())
}

#[laravel::test]
async fn the_profile_needs_a_sign_in(app: Application) {
    app.get(PROFILE).await.assert_redirect_to("/sign-in");
    app.put(PROFILE).json(json!({ "name": "Pen" })).await.assert_status(401);
    app.post("/account/e-mail")
        .json(json!({ "email": "sam@example.test" }))
        .await
        .assert_status(401);
}
