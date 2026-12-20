// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The own sections of Mijn account: a new set of recovery codes, the appearance and the sessions.

use app::mail::{PasskeyNotice, RecoveryCodeMail};
use app::models::{AuditAction, AuditRecord, PasskeyChange, VerenigingId};
use laravel::mail;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::sign_in::{Authenticator, UP, UV, enrolled, follow, invited, signed_in};

const CODES: &str = "/account/herstelcodes";

/// Returns the codes a recovery-codes page shows.
fn codes(page: &TestResponse) -> Vec<String> {
    page.assert_inertia()
        .component("Auth/RecoveryCodes")
        .prop("codes")
        .and_then(Value::as_array)
        .expect("codes")
        .iter()
        .filter_map(|code| code.as_str().map(str::to_owned))
        .collect()
}

/// Enrols the penningmeester of a new vereniging; returns the session, its codes and the passkey.
async fn enrolled_with_codes(
    app: &Application,
) -> laravel::Result<(VerenigingId, TestResponse, Vec<String>, Authenticator)> {
    let (vereniging, link) = invited(app, "Synthetica").await?;
    let (session, passkey) = enrolled(app, &link).await;
    let codes = codes(&follow(app, &session).await);

    Ok((vereniging, session, codes, passkey))
}

async fn issued(vereniging: VerenigingId) -> laravel::Result<u64> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::RecoveryCodesIssued))
                .count()
                .await
        })
        .await
}

// NOTE: decision on #1091 (2026-12-20); ASVS 5.0 7.5.1 and 6.3.7: a new set asks a fresh sign-in,
// the old codes stop working at once, and the user hears of it.
#[laravel::test]
async fn a_new_set_of_recovery_codes_needs_a_fresh_sign_in_and_ends_the_old(app: Application) -> laravel::Result<()> {
    let (vereniging, session, old, mut passkey) = enrolled_with_codes(&app).await?;
    let queue = queue::fake();

    let page = app.get(CODES).with_cookies_from(&session).await;
    let confirm = page
        .assert_inertia()
        .component("Account/Herstelcodes")
        .equals("left", 10)
        .equals("total", 10)
        .prop("confirm")
        .cloned()
        .expect("confirm");

    // Without a fresh sign-in nothing changes.
    app.post(CODES)
        .with_cookies_from(&page)
        .json(json!({}))
        .await
        .assert_status(422);
    assert_eq!(issued(vereniging).await?, 1);

    let page = app.get(CODES).with_cookies_from(&session).await;
    let confirm_again = page.assert_inertia().prop("confirm").cloned().expect("confirm");
    assert_ne!(confirm, confirm_again, "a challenge is used once");
    passkey.counter = 2;
    let renewed = app
        .post(CODES)
        .with_cookies_from(&page)
        .json(json!({ "confirmation": passkey.get(&confirm_again, UP | UV) }))
        .await;
    renewed.assert_redirect_to("/recovery-codes");
    let new = codes(&follow(&app, &renewed).await);
    assert_eq!(new.len(), 10);
    assert!(new.iter().all(|code| !old.contains(code)));
    assert_eq!(issued(vereniging).await?, 2);
    let notices = queue.pushed::<PasskeyNotice>();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].job().change, PasskeyChange::RecoveryCodesRenewed);

    app.get(CODES)
        .with_cookies_from(&renewed)
        .await
        .assert_inertia()
        .equals("left", 10)
        .equals("total", 10);

    // An old code no longer starts a recovery; a new one does.
    let mail = mail::fake();
    for (code, sent) in [(&old[0], 0), (&new[0], 1)] {
        let start = app.get("/recovery").await;
        app.post("/recovery")
            .with_cookies_from(&start)
            .form([("email", "pen@example.test"), ("code", code.as_str())])
            .await;
        assert_eq!(mail.queued::<RecoveryCodeMail>().len(), sent);
    }

    Ok(())
}

#[laravel::test]
async fn a_stale_or_wrong_sign_in_makes_no_new_codes(app: Application) -> laravel::Result<()> {
    let (vereniging, session, _, mut passkey) = enrolled_with_codes(&app).await?;
    let page = app.get(CODES).with_cookies_from(&session).await;
    let confirm = page.assert_inertia().prop("confirm").cloned().expect("confirm");

    // Without user verification the answer is refused.
    passkey.counter = 2;
    app.post(CODES)
        .with_cookies_from(&page)
        .json(json!({ "confirmation": passkey.get(&confirm, UP) }))
        .await
        .assert_status(422);
    // Another authenticator is no passkey of the user.
    let page = app.get(CODES).with_cookies_from(&session).await;
    let confirm = page.assert_inertia().prop("confirm").cloned().expect("confirm");
    app.post(CODES)
        .with_cookies_from(&page)
        .json(json!({ "confirmation": Authenticator::new().get(&confirm, UP | UV) }))
        .await
        .assert_status(422);
    assert_eq!(issued(vereniging).await?, 1);

    Ok(())
}

#[laravel::test]
async fn the_account_pages_need_a_sign_in(app: Application) {
    for page in [CODES, "/account/weergave", "/account/sessies"] {
        app.get(page).await.assert_redirect_to("/sign-in");
    }
    app.post(CODES).json(json!({})).await.assert_status(401);
}

#[laravel::test(app = sessions_in_the_database)]
async fn a_wrong_or_stale_sign_in_ends_no_session(app: Application) -> laravel::Result<()> {
    let (_, here, _, mut passkey) = enrolled_with_codes(&app).await?;
    passkey.counter = 2;
    let phone = signed_in(&app, "/sign-in/passkey", &passkey, UP | UV).await;
    phone.assert_authenticated();

    // Without user verification, from another authenticator, or after the challenge's 10 minutes.
    let page = app.get("/account/sessies").with_cookies_from(&here).await;
    let confirm = page.assert_inertia().prop("confirm").cloned().expect("confirm");
    passkey.counter += 1;
    app.delete("/sessions/others")
        .with_cookies_from(&page)
        .json(json!({ "confirmation": passkey.get(&confirm, UP) }))
        .await
        .assert_invalid(&["credential"]);
    let page = app.get("/account/sessies").with_cookies_from(&here).await;
    let confirm = page.assert_inertia().prop("confirm").cloned().expect("confirm");
    app.delete("/sessions/others")
        .with_cookies_from(&page)
        .json(json!({ "confirmation": Authenticator::new().get(&confirm, UP | UV) }))
        .await
        .assert_invalid(&["credential"]);
    let page = app.get("/account/sessies").with_cookies_from(&here).await;
    let confirm = page.assert_inertia().prop("confirm").cloned().expect("confirm");
    app.travel(11.minutes());
    passkey.counter += 1;
    app.delete("/sessions/others")
        .with_cookies_from(&page)
        .json(json!({ "confirmation": passkey.get(&confirm, UP | UV) }))
        .await
        .assert_invalid(&["credential"]);
    app.get("/home").with_cookies_from(&phone).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn the_appearance_page_renders(app: Application) -> laravel::Result<()> {
    let (_, session, _, _) = enrolled_with_codes(&app).await?;
    app.get("/account/weergave")
        .with_cookies_from(&session)
        .await
        .assert_inertia()
        .component("Account/Weergave");

    Ok(())
}

/// The app with its sessions in the database table, as in production.
pub(crate) fn sessions_in_the_database() -> Application {
    app::testing::configure()
        .with_env("SESSION_DRIVER", "database")
        .create()
}

const IPHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";

// NOTE: decision on #1091 (2026-12-20); ASVS 5.0 7.5.2 and 7.4.3: the user sees where they are
// signed in and, after a fresh sign-in, ends every other session.
#[laravel::test(app = sessions_in_the_database)]
async fn a_user_sees_the_sessions_and_ends_the_others(app: Application) -> laravel::Result<()> {
    let (_, here, _, mut passkey) = enrolled_with_codes(&app).await?;
    passkey.counter = 2;
    let phone = signed_in(&app, "/sign-in/passkey", &passkey, UP | UV).await;
    phone.assert_authenticated();
    let phone = app
        .get("/home")
        .with_cookies_from(&phone)
        .header("user-agent", IPHONE)
        .await;

    let page = app.get("/account/sessies").with_cookies_from(&here).await;
    let sessions = page
        .assert_inertia()
        .component("Account/Sessies")
        .has_count("sessions", 2)
        .prop("sessions")
        .cloned()
        .expect("sessions");
    let current: Vec<&Value> = sessions
        .as_array()
        .expect("sessions")
        .iter()
        .filter(|session| session["current"] == true)
        .collect();
    assert_eq!(current.len(), 1);
    assert!(
        sessions
            .as_array()
            .expect("sessions")
            .iter()
            .any(|session| session["platform"] == "iPhone"
                && session["browser"] == "Safari"
                && session["current"] == false)
    );
    assert!(!page.text().contains("127.0.0.1"), "no network address");

    // NOTE: ASVS 5.0 7.5.2: ending them asks a fresh sign-in first.
    let confirm = page.assert_inertia().prop("confirm").cloned().expect("confirm");
    app.delete("/sessions/others")
        .with_cookies_from(&page)
        .from("/account/sessies")
        .json(json!({}))
        .await
        .assert_invalid(&["credential"]);
    app.get("/home").with_cookies_from(&phone).await.assert_ok();

    let page = app.get("/account/sessies").with_cookies_from(&here).await;
    let stale = confirm;
    let confirm = page.assert_inertia().prop("confirm").cloned().expect("confirm");
    assert_ne!(stale, confirm, "a challenge is used once");
    passkey.counter += 1;
    let ended = app
        .delete("/sessions/others")
        .with_cookies_from(&page)
        .from("/account/sessies")
        .json(json!({ "confirmation": passkey.get(&confirm, UP | UV) }))
        .await;
    ended.assert_redirect_to("/account/sessies");
    follow(&app, &ended)
        .await
        .assert_inertia()
        .has_count("sessions", 1)
        .flash("endedOthers", true);
    app.get("/home")
        .with_cookies_from(&phone)
        .await
        .assert_redirect_to("/sign-in");

    Ok(())
}
