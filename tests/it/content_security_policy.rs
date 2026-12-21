// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Content-Security-Policy on every response and its violation reports (ASVS 5.0 3.4.3,
//! 3.4.6 and 3.4.7).

use app::http::middleware::SignedIn;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use sentry::SentryFutureExt;
use serde_json::json;
use std::sync::Arc;

use super::verenigingen::vereniging;
use crate::log::capture;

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
        "report-to csp; report-uri /api/csp-report",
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
    assert_eq!(landing.header("reporting-endpoints"), Some("csp=\"/api/csp-report\""));
}

/// The SSR server renders Base UI's inline scripts from the page, so the page names the policy's nonce.
#[laravel::test(app = enforced)]
async fn the_page_carries_the_nonce_of_its_policy(app: Application) {
    let landing = app.get("/").await;
    let nonce = nonce_of(&landing);
    landing.assert_inertia().equals("cspNonce", nonce);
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

/// Posts a violation report and returns what the app logged.
async fn report(app: &Application, content_type: &str, body: &str) -> String {
    let (written, response) = capture(
        app.post("/api/csp-report")
            .header("content-type", content_type)
            .body(body.to_owned()),
    )
    .await;
    response.assert_no_content();
    written
}

// NOTE: ASVS 5.0 3.4.7: the page address of a report can carry a search term or an amount, so the
// log keeps only the directive and the blocked origin.
#[laravel::test(app = enforced)]
async fn a_report_uri_violation_is_logged_without_the_page_or_the_blocked_path(app: Application) {
    let body = json!({ "csp-report": {
        "document-uri": "https://opencash.example.test/boekingen?zoek=Sam%20Proef",
        "effective-directive": "script-src-elem",
        "blocked-uri": "https://bo:proef@cdn.example.test/track.js?member=42",
    }});
    let written = report(&app, "application/csp-report", &body.to_string()).await;

    let line = written
        .lines()
        .find(|line| line.contains("Content-Security-Policy violation"))
        .expect("a logged violation");
    assert!(line.contains("directive=\"script-src-elem\""), "{line}");
    assert!(line.contains("blocked=\"https://cdn.example.test\""), "{line}");
    for leaked in ["zoek", "Sam", "bo:proef", "track.js", "member=42"] {
        assert!(!written.contains(leaked), "{leaked} in the log");
    }
}

#[laravel::test(app = enforced)]
async fn a_reporting_api_batch_logs_each_violation(app: Application) {
    let body = json!([
        { "type": "csp-violation", "url": "https://opencash.example.test/home?boekjaar=3",
          "body": { "effectiveDirective": "script-src-elem", "blockedURL": "inline" } },
        { "type": "csp-violation", "url": "https://opencash.example.test/home",
          "body": { "effectiveDirective": "<script>", "blockedURL": "javascript:alert(1)" } },
    ]);
    let written = report(&app, "application/reports+json", &body.to_string()).await;

    let lines: Vec<_> = written
        .lines()
        .filter(|line| line.contains("Content-Security-Policy violation"))
        .collect();
    assert_eq!(lines.len(), 2, "{written}");
    assert!(
        lines[0].contains("directive=\"script-src-elem\"") && lines[0].contains("blocked=\"inline\""),
        "{}",
        lines[0]
    );
    assert!(
        lines[1].contains("directive=\"other\"") && lines[1].contains("blocked=\"other\""),
        "{}",
        lines[1]
    );
    assert!(!written.contains("boekjaar") && !written.contains("alert"), "{written}");
}

#[laravel::test(app = enforced)]
async fn a_report_that_is_not_json_is_refused(app: Application) {
    app.post("/api/csp-report")
        .header("content-type", "application/csp-report")
        .body("not json")
        .await
        .assert_status(400);
}

// NOTE: the Sentry summary keeps the directive and the blocked origin only; the page address,
// the blocked path and query, the sample and the body stay out (issue #467).
#[laravel::test(app = enforced)]
async fn a_violation_reaches_sentry_with_only_its_directive_and_origin(app: Application) {
    let transport = sentry::test::TestTransport::new();
    let options = sentry::ClientOptions::new()
        .dsn("https://public@sentry.example.test/1")
        .transport(transport.clone());
    let hub = Arc::new(sentry::Hub::new(Some(Arc::new(options.into())), Arc::default()));
    let body = json!({ "csp-report": {
        "document-uri": "https://opencash.example.test/boekingen?zoek=Sam%20Proef",
        "effective-directive": "script-src-elem",
        "blocked-uri": "https://bo:proef@cdn.example.test/track.js?member=42",
        "script-sample": "bedrag=123456",
    }});
    async {
        report(&app, "application/csp-report", &body.to_string()).await;
    }
    .bind_hub(hub)
    .await;

    let events = transport.fetch_and_clear_events();
    assert_eq!(events.len(), 1);
    let event = &events[0];
    assert_eq!(event.message.as_deref(), Some("Content-Security-Policy violation"));
    let tags: Vec<_> = event
        .tags
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    assert_eq!(
        tags,
        [
            ("csp.blocked", "https://cdn.example.test"),
            ("csp.directive", "script-src-elem")
        ]
    );
    assert!(event.request.is_none() && event.user.is_none() && event.extra.is_empty());
    let sent = serde_json::to_string(event).expect("an event serialises");
    for kept_out in [
        "boekingen",
        "zoek",
        "Sam",
        "bo:proef",
        "track.js",
        "member",
        "bedrag",
        "123456",
    ] {
        assert!(!sent.contains(kept_out), "the event holds {kept_out}: {sent}");
    }
}
