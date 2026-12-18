// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The devices a user signed in from, and the notice of a sign-in from another one.

use app::models::{DEVICE_COOKIE, KnownDevice, UnknownDeviceMail, UnknownDeviceNotice, VerenigingId};
use laravel::mail;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::sign_in::{Authenticator, UP, UV, enrolled, invited};

/// Signs in with `passkey` from a browser that holds the device cookie `device`, if any.
async fn sign_in(app: &Application, passkey: &mut Authenticator, device: Option<&str>) -> TestResponse {
    passkey.counter += 1;
    let prompt = app.get("/v/synthetica");
    let page = match device {
        Some(device) => prompt.cookie(DEVICE_COOKIE, device).await,
        None => prompt.await,
    };
    let options = page
        .assert_inertia()
        .component("Auth/Passkey")
        .prop("options")
        .cloned()
        .expect("options");
    let answer = app
        .post("/sign-in/passkey")
        .with_cookies_from(&page)
        .json(passkey.get(&options, UP | UV));
    let response = match device {
        Some(device) => answer.cookie(DEVICE_COOKIE, device).await,
        None => answer.await,
    };
    response.assert_authenticated();

    response
}

fn device(response: &TestResponse) -> String {
    response.cookie(DEVICE_COOKIE).expect("the device cookie")
}

async fn devices(vereniging: VerenigingId) -> laravel::Result<Vec<KnownDevice>> {
    vereniging.scope(async || KnownDevice::query().get().await).await
}

// NOTE: ASVS 5.0 6.3.5 and the decision on #445: a sign-in from a browser the user did not sign in
// from in 90 days mails the user; the first passkey and a known browser send nothing.
#[laravel::test]
async fn the_first_passkey_makes_its_browser_known_without_a_notice(app: Application) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica", "synthetica").await?;
    let queue = queue::fake();
    let (enrolment, _) = enrolled(&app, &link).await;

    let cookie = device(&enrolment);
    assert_eq!(URL_SAFE_LEN, cookie.len(), "{cookie}");
    queue.assert_not_pushed::<UnknownDeviceNotice>();
    let known = devices(vereniging).await?;
    assert_eq!(known.len(), 1);
    assert_eq!(known[0].hash.len(), 32);
    assert!(
        !known[0]
            .hash
            .windows(cookie.len())
            .any(|window| window == cookie.as_bytes()),
        "only a hash is stored"
    );

    Ok(())
}

/// 32 random bytes in unpadded base64url.
const URL_SAFE_LEN: usize = 43;

#[laravel::test]
async fn a_known_browser_signs_in_without_a_notice(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica", "synthetica").await?;
    let (enrolment, mut passkey) = enrolled(&app, &link).await;
    let cookie = device(&enrolment);
    let queue = queue::fake();

    let again = sign_in(&app, &mut passkey, Some(&cookie)).await;

    queue.assert_not_pushed::<UnknownDeviceNotice>();
    assert_eq!(device(&again), cookie);

    Ok(())
}

#[laravel::test]
async fn a_sign_in_from_another_browser_mails_the_user_the_time_only(app: Application) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica", "synthetica").await?;
    let (enrolment, mut passkey) = enrolled(&app, &link).await;
    let first = device(&enrolment);
    let queue = queue::fake();

    let other = sign_in(&app, &mut passkey, None).await;

    assert_ne!(device(&other), first);
    let pushed = queue.pushed::<UnknownDeviceNotice>();
    assert_eq!(pushed.len(), 1);
    let job = pushed[0].job();
    let payload = format!("{job:?}");
    assert!(
        !payload.contains("pen@example.test") && !payload.contains("Pen"),
        "{payload}"
    );
    assert_eq!(devices(vereniging).await?.len(), 2);

    let mail = mail::fake();
    app.job(UnknownDeviceNotice { ..*job }).await.assert_succeeded();
    let time = job.at.in_tz("Europe/Amsterdam")?.strftime("%Y-%m-%d %H:%M").to_string();
    mail.assert_sent_times::<UnknownDeviceMail>(1);
    mail.assert_sent_where::<UnknownDeviceMail>(|sent| {
        let text = sent.text().unwrap_or_default();
        // NOTE: #608: the notice does not name the vereniging.
        sent.has_to("pen@example.test")
            && text.contains(&time)
            && !text.contains("Synthetica")
            && text.contains("/account/passkeys")
    });

    // The new browser is known from now on.
    let queue = queue::fake();
    sign_in(&app, &mut passkey, Some(&device(&other))).await;
    queue.assert_not_pushed::<UnknownDeviceNotice>();

    Ok(())
}

#[laravel::test]
async fn a_browser_unused_for_90_days_is_unknown_again(app: Application) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica", "synthetica").await?;
    let (enrolment, mut passkey) = enrolled(&app, &link).await;
    let cookie = device(&enrolment);

    app.travel(89.days());
    let queue = queue::fake();
    sign_in(&app, &mut passkey, Some(&cookie)).await;
    queue.assert_not_pushed::<UnknownDeviceNotice>();

    app.travel(90.days());
    let queue = queue::fake();
    sign_in(&app, &mut passkey, Some(&cookie)).await;
    queue.assert_pushed_times::<UnknownDeviceNotice>(1);
    // The stale row made way for the new one.
    assert_eq!(devices(vereniging).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn a_browser_known_to_one_account_is_unknown_to_another(app: Application) -> laravel::Result<()> {
    let (synthetica, link) = invited(&app, "Synthetica", "synthetica").await?;
    let (enrolment, _) = enrolled(&app, &link).await;
    let cookie = device(&enrolment);
    let (analogica, other) = invited(&app, "Analogica", "analogica").await?;
    let (_, mut passkey) = enrolled(&app, &other).await;
    let queue = queue::fake();

    passkey.counter += 1;
    let page = app.get("/v/analogica").cookie(DEVICE_COOKIE, &cookie).await;
    let options: Value = page.assert_inertia().prop("options").cloned().expect("options");
    let response = app
        .post("/sign-in/passkey")
        .with_cookies_from(&page)
        .cookie(DEVICE_COOKIE, &cookie)
        .json(passkey.get(&options, UP | UV))
        .await;

    response.assert_authenticated();
    queue.assert_pushed_times::<UnknownDeviceNotice>(1);
    // The browser keeps one cookie for both accounts.
    assert_eq!(device(&response), cookie);
    // Each vereniging sees only its own rows: the browser of the first passkey and this one.
    assert_eq!(devices(analogica).await?.len(), 2);
    assert_eq!(devices(synthetica).await?.len(), 1);

    Ok(())
}
