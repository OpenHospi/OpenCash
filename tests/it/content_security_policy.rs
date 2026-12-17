// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Content-Security-Policy on every response (ASVS 5.0 3.4.3 and 3.4.6).

use app::http::middleware::SignedIn;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use super::verenigingen::vereniging;

fn enforced() -> Application {
    app::testing::configure().with_env("APP_DEBUG", "false").create()
}

fn in_debug_mode() -> Application {
    app::testing::configure().with_env("APP_DEBUG", "true").create()
}

/// Returns the nonce of the enforced policy after checking the directives every page needs, and
/// that the page's own script carries that nonce.
fn nonce_of(response: &TestResponse) -> String {
    let policy = response
        .header("content-security-policy")
        .expect("a Content-Security-Policy header");
    for directive in [
        "default-src 'self'",
        "object-src 'none'",
        "base-uri 'none'",
        "frame-ancestors 'none'",
        "form-action 'self'",
    ] {
        assert!(policy.contains(directive), "{directive} missing from {policy}");
    }
    let nonce = policy
        .split("script-src 'nonce-")
        .nth(1)
        .and_then(|rest| rest.split('\'').next())
        .expect("a script nonce")
        .to_owned();
    assert!(policy.contains(&format!("script-src 'nonce-{nonce}' 'strict-dynamic';")));
    assert_eq!(nonce.len(), 32);
    response.assert_see(&format!("<script nonce=\"{nonce}\">"));
    nonce
}

#[laravel::test(app = enforced)]
async fn the_landing_page_and_the_sign_in_page_carry_a_policy_with_a_fresh_nonce(app: Application) {
    let landing = app.get("/").await;
    landing.assert_ok();
    let sign_in = app.get("/sign-in").await;
    sign_in.assert_ok();

    assert_ne!(nonce_of(&landing), nonce_of(&sign_in));
}

#[laravel::test(app = enforced)]
async fn a_page_of_the_app_carries_the_policy(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let now = laravel::now().timestamp();
    let home = app
        .get("/home")
        .acting_as(&pen)
        .with_session(json!({ "signed_in": SignedIn { vereniging: a, at: now, seen: now } }))
        .await;
    home.assert_ok().assert_inertia().component("Home");
    nonce_of(&home);
    Ok(())
}

#[laravel::test(app = enforced)]
async fn a_page_that_does_not_exist_cannot_be_framed_either(app: Application) {
    let missing = app.get("/no-such-page").await;
    missing.assert_not_found();
    let policy = missing
        .header("content-security-policy")
        .expect("a Content-Security-Policy header");
    assert!(policy.contains("frame-ancestors 'none'"), "{policy}");
}

#[laravel::test(app = in_debug_mode)]
async fn debug_mode_only_reports_what_the_policy_would_block(app: Application) {
    let landing = app.get("/").await;
    landing.assert_ok();
    assert_eq!(landing.header("content-security-policy"), None);
    assert!(
        landing
            .header("content-security-policy-report-only")
            .is_some_and(|policy| policy.contains("script-src 'nonce-"))
    );
}
