// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The vereniging switcher: the accounts of the signed-in address, and a switch that asks each
//! vereniging's own sign-in once per session.

use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::sign_in::{Authenticator, UP, UV, enrolled, follow, invited, signed_in};

/// Posts a switch to `vereniging` with the cookies of `from`.
async fn switch(app: &Application, from: &TestResponse, vereniging: i64) -> TestResponse {
    app.post("/vereniging-switches")
        .with_cookies_from(from)
        .from("/home")
        .json(json!({ "vereniging": vereniging }))
        .await
}

/// Opens the home page with the cookies of `from`, and returns it.
async fn home(app: &Application, from: &TestResponse) -> TestResponse {
    app.get("/home").with_cookies_from(from).await
}

/// Answers the switch's passkey prompt that `from` leads to with `passkey`.
async fn answer(app: &Application, from: &TestResponse, passkey: &mut Authenticator) -> TestResponse {
    let prompt = follow(app, from).await;
    let options = prompt
        .assert_inertia()
        .component("Auth/Passkey")
        .prop("options")
        .cloned()
        .expect("options");
    passkey.counter += 1;

    app.post("/vereniging-switches/passkey")
        .with_cookies_from(&prompt)
        .json(passkey.get(&options, UP | UV))
        .await
}

// NOTE: owner, 2026-12-19 (#812): the switcher lists the verenigingen where the signed-in address has
// an account that can sign in, and a switch asks that vereniging's own sign-in first.
// NOTE: ASVS 5.0 6.8.1: the shared address never signs the other account in; its own passkey does.
#[laravel::test]
async fn a_switch_asks_the_other_verenigings_passkey_once_per_session(app: Application) -> laravel::Result<()> {
    let (a, link_a) = invited(&app, "A").await?;
    let (_, mut in_a) = enrolled(&app, &link_a).await;
    let (b, link_b) = invited(&app, "B").await?;
    let (_, mut in_b) = enrolled(&app, &link_b).await;
    // An account that never accepted its invitation cannot sign in, so it is not offered.
    let (c, _) = invited(&app, "C").await?;
    let (a, b, c) = (i64::from(a), i64::from(b), i64::from(c));

    in_a.counter = 2;
    let session = signed_in(&app, "/sign-in/passkey", &in_a, UP | UV).await;
    home(&app, &session)
        .await
        .assert_inertia()
        .equals("shell.vereniging", "A")
        .equals(
            "memberships",
            json!([
                { "id": a, "name": "A", "logo": null, "current": true },
                { "id": b, "name": "B", "logo": null, "current": false },
            ]),
        );

    switch(&app, &session, c)
        .await
        .assert_invalid_messages(&[("vereniging", "unknownVereniging")]);
    let to_b = switch(&app, &session, b).await;
    to_b.assert_redirect_to("/vereniging-switches/passkey");
    // The address's accounts carry the same name, so the prompt offers B's own passkey only.
    follow(&app, &to_b)
        .await
        .assert_inertia()
        .equals("vereniging", "B")
        .equals("action", "/vereniging-switches/passkey")
        .equals(
            "options.publicKey.allowCredentials",
            json!([{ "type": "public-key", "id": in_b.credential_id() }]),
        );
    // A's passkey does not open B, and the session stays in A.
    answer(&app, &to_b, &mut in_a).await.assert_status(422);
    home(&app, &to_b).await.assert_inertia().equals("shell.vereniging", "A");

    let in_b_now = answer(&app, &to_b, &mut in_b).await;
    in_b_now.assert_redirect_to("/home").assert_authenticated();
    home(&app, &in_b_now)
        .await
        .assert_inertia()
        .equals("shell.vereniging", "B");

    // Back to A, which this session signed in to already: no new sign-in.
    let back = switch(&app, &in_b_now, a).await;
    back.assert_redirect_to("/home");
    home(&app, &back).await.assert_inertia().equals("shell.vereniging", "A");
    // And to B again.
    let again = switch(&app, &back, b).await;
    again.assert_redirect_to("/home");
    home(&app, &again)
        .await
        .assert_inertia()
        .equals("shell.vereniging", "B");

    Ok(())
}

// NOTE: ASVS 5.0 7.4.1: a sign-in the session kept still ends when its user ends every own session.
#[laravel::test]
async fn a_kept_sign_in_ends_with_its_users_sessions(app: Application) -> laravel::Result<()> {
    let (a, link_a) = invited(&app, "A").await?;
    let (_, mut in_a) = enrolled(&app, &link_a).await;
    let (b, link_b) = invited(&app, "B").await?;
    let (_, mut in_b) = enrolled(&app, &link_b).await;

    in_a.counter = 2;
    let session = signed_in(&app, "/sign-in/passkey", &in_a, UP | UV).await;
    let in_b_now = answer(&app, &switch(&app, &session, i64::from(b)).await, &mut in_b).await;
    // A's account ends its sessions on another device.
    in_a.counter = 3;
    let elsewhere = signed_in(&app, "/sign-in/passkey", &in_a, UP | UV).await;
    app.delete("/sessions")
        .with_cookies_from(&elsewhere)
        .await
        .assert_redirect();

    let back = switch(&app, &in_b_now, i64::from(a)).await;
    back.assert_redirect_to("/home");
    home(&app, &back).await.assert_redirect_to("/sign-in");

    Ok(())
}

#[laravel::test]
async fn a_guest_cannot_switch(app: Application) -> laravel::Result<()> {
    let (a, _) = invited(&app, "A").await?;

    app.post("/vereniging-switches")
        .json(json!({ "vereniging": i64::from(a) }))
        .await
        .assert_status(401);
    app.get("/vereniging-switches/passkey")
        .await
        .assert_redirect_to("/sign-in");

    Ok(())
}
