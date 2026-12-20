// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The vereniging switcher towards an account that signs in at its vereniging's issuer.

use super::*;

// NOTE: ASVS 5.0 6.8.1 (owner, 2026-12-19; #812): a switch to an account linked to its vereniging's
// issuer goes through that issuer with that vereniging's own client, never on the shared address.
#[laravel::test]
async fn a_switch_to_an_issuer_account_signs_in_at_its_issuer(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen_a) = vereniging(&app, "A").await?;
    connect(&app, a, &pen_a).await;
    let (b, pen_b) = vereniging(&app, "B").await?;
    connect(&app, b, &pen_b).await;
    let in_a = join(&app, &idp, a, "71", "lid@example.test").await;
    join(&app, &idp, b, "72", "lid@example.test")
        .await
        .assert_redirect_to("/home");

    let to_b = app
        .post("/vereniging-switches")
        .with_cookies_from(&in_a)
        .from("/home")
        .json(json!({ "vereniging": i64::from(b) }))
        .await;
    let request = authorization(&to_b);
    // Still in A until B's issuer answers.
    app.get("/home")
        .with_cookies_from(&to_b)
        .await
        .assert_inertia()
        .equals("shell.vereniging", "A");

    idp.answer(
        idp.sign(&claims("72", &request["nonce"])),
        info("72", "lid@example.test"),
    );
    let in_b = callback(&app, &to_b, &format!("code=c1&state={}", request["state"])).await;
    in_b.assert_redirect_to("/home");
    app.get("/home")
        .with_cookies_from(&in_b)
        .await
        .assert_inertia()
        .equals("shell.vereniging", "B");

    Ok(())
}
