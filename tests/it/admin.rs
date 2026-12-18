// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The platform admin dashboard: its own host (or `/admin` locally), its sign-in through Google
//! Workspace against recorded synthetic Google answers, its roles, and its database user, which
//! reads metadata only (docs/ARCHITECTURE.md 4.1 and 4.4).

use app::config::database::ADMIN_CONNECTION;
use app::models::{
    AdminAction, AdminAuditReason, AdminAuditRecord, AdminRole, Vereniging, VerenigingId, VerenigingStatus,
};
use aws_lc_rs::rand::SystemRandom;
// pq-exempt: Google signs its ID tokens with RS256 only, the issuer exception of ARCHITECTURE 4.2 (#80); this is a test issuer key.
use aws_lc_rs::rsa::{KeyPair, KeySize};
use aws_lc_rs::signature::{KeyPair as _, RSA_PKCS1_SHA256};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::db;
use laravel::http::client;
use laravel::model::update;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::database::with_own_database;

const CLIENT_ID: &str = "admin-client.apps.example.test";
const SUPPORT: &str = "opencash-admin-support@opencash.nl";
const BESTUUR: &str = "opencash-admin-bestuur@opencash.nl";
const SIGN_IN: [(&str, &str); 5] = [
    ("ADMIN_GOOGLE_CLIENT_ID", CLIENT_ID),
    ("ADMIN_GOOGLE_CLIENT_SECRET", "synthetic-secret"),
    ("ADMIN_GOOGLE_HD", "openhospi.nl"),
    ("ADMIN_GROUP_SUPPORT", SUPPORT),
    ("ADMIN_GROUP_BESTUUR", BESTUUR),
];
const HOST_MODE: [(&str, &str); 6] = [
    ("ADMIN_HOST", "admin.localhost"),
    ("ADMIN_GOOGLE_CLIENT_ID", CLIENT_ID),
    ("ADMIN_GOOGLE_CLIENT_SECRET", "synthetic-secret"),
    ("ADMIN_GOOGLE_HD", "openhospi.nl"),
    ("ADMIN_GROUP_SUPPORT", SUPPORT),
    ("ADMIN_GROUP_BESTUUR", BESTUUR),
];

/// What Google says about the person who signs in.
struct Person {
    sub: &'static str,
    email: &'static str,
    hd: Option<&'static str>,
    verified: bool,
    groups: &'static [&'static str],
}

const SUPPORTER: Person = Person {
    sub: "1001",
    email: "support@openhospi.nl",
    hd: Some("openhospi.nl"),
    verified: true,
    groups: &[SUPPORT],
};
const BOARD_MEMBER: Person = Person {
    sub: "1002",
    email: "bestuur@openhospi.nl",
    hd: Some("openhospi.nl"),
    verified: true,
    groups: &[SUPPORT, BESTUUR],
};

/// A synthetic Google: one RSA key for its ID tokens, the JWKS that publishes it.
struct Google {
    // pq-exempt: a test stand-in for Google's RS256 issuer key (ARCHITECTURE 4.2, #80).
    key: KeyPair,
}

impl Google {
    fn new() -> Self {
        Self {
            key: KeyPair::generate(KeySize::Rsa2048).expect("a key"),
        }
    }

    fn jwks(&self) -> Value {
        let (n, e) = modulus_and_exponent(self.key.public_key().as_ref());
        json!({ "keys": [{
            "kid": "k1",
            "kty": "RSA",
            "alg": "RS256",
            "use": "sig",
            "n": URL_SAFE_NO_PAD.encode(n),
            "e": URL_SAFE_NO_PAD.encode(e),
        }]})
    }

    /// Signs `claims` as an RS256 ID token with key `k1`.
    fn sign(&self, claims: &Value) -> String {
        let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"RS256","kid":"k1","typ":"JWT"}"#);
        let payload = URL_SAFE_NO_PAD.encode(claims.to_string());
        let signed = format!("{header}.{payload}");
        let mut signature = vec![0; self.key.public_modulus_len()];
        self.key
            .sign(
                &RSA_PKCS1_SHA256,
                &SystemRandom::new(),
                signed.as_bytes(),
                &mut signature,
            )
            .expect("a signature");
        format!("{signed}.{}", URL_SAFE_NO_PAD.encode(signature))
    }

    fn claims(person: &Person, nonce: &str) -> Value {
        let now = laravel::now().timestamp().as_second();
        let mut claims = json!({
            "iss": "https://accounts.google.com",
            "aud": CLIENT_ID,
            "azp": CLIENT_ID,
            "sub": person.sub,
            "email": person.email,
            "email_verified": person.verified,
            "nonce": nonce,
            "iat": now,
            "exp": now + 3600,
        });
        if let Some(hd) = person.hd {
            claims["hd"] = json!(hd);
        }
        claims
    }

    /// Fakes Google's token endpoint, JWKS and Cloud Identity for one sign-in with `id_token`.
    fn answer(&self, id_token: String, groups: &[&str]) -> client::HttpFake {
        let memberships: Vec<Value> = groups
            .iter()
            .map(|group| json!({ "groupKey": { "id": group }, "group": "groups/x", "labels": {} }))
            .collect();
        client::fake()
            .with(
                "oauth2.googleapis.com/token",
                json!({ "access_token": "synthetic-access", "id_token": id_token, "token_type": "Bearer" }),
            )
            .with("www.googleapis.com/oauth2/v3/certs", self.jwks())
            .with("cloudidentity.googleapis.com/*", json!({ "memberships": memberships }))
            .prevent_stray_requests()
    }
}

/// Reads `n` and `e` from a DER `RSAPublicKey` (RFC 8017 A.1.1), as a JWK carries them (RFC 7518
/// 6.3.1): big-endian, without a leading zero.
fn modulus_and_exponent(der: &[u8]) -> (&[u8], &[u8]) {
    fn element(der: &[u8]) -> (&[u8], &[u8]) {
        let (length, start) = match der[1] {
            short if short < 0x80 => (usize::from(short), 2),
            long => {
                let bytes = usize::from(long & 0x7f);
                let length = der[2..2 + bytes]
                    .iter()
                    .fold(0, |sum, byte| sum << 8 | usize::from(*byte));
                (length, 2 + bytes)
            }
        };
        (&der[start..start + length], &der[start + length..])
    }
    let (sequence, _) = element(der);
    let (n, rest) = element(sequence);
    let (e, _) = element(rest);
    (n.strip_prefix(&[0]).unwrap_or(n), e.strip_prefix(&[0]).unwrap_or(e))
}

/// The query parameters of the address Google is sent to.
fn sent_to_google(response: &TestResponse) -> Vec<(String, String)> {
    let location = response.header("location").expect("a redirect");
    assert!(
        location.starts_with("https://accounts.google.com/o/oauth2/v2/auth?"),
        "{location}"
    );
    url::Url::parse(location)
        .expect("a URL")
        .query_pairs()
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect()
}

fn param<'a>(params: &'a [(String, String)], key: &str) -> &'a str {
    params
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.as_str())
        .unwrap_or_else(|| panic!("no {key}"))
}

/// Starts a sign-in at `start` and returns Google's answer to the callback at `callback`, with the
/// claims `edit` makes of the person's.
async fn sign_in_with(
    app: &Application,
    google: &Google,
    (start, callback): (&str, &str),
    person: &Person,
    edit: impl FnOnce(&mut Value),
) -> TestResponse {
    let started = app.get(start).await;
    let params = sent_to_google(&started);
    let mut claims = Google::claims(person, param(&params, "nonce"));
    edit(&mut claims);
    let _google = google.answer(google.sign(&claims), person.groups);
    let state = param(&params, "state");
    app.get(format!(
        "{callback}?state={state}&code=synthetic-code&iss=https%3A%2F%2Faccounts.google.com"
    ))
    .with_cookies_from(&started)
    .await
}

const LOCAL: (&str, &str) = ("/admin/auth/google/redirect", "/auth/google/callback");

async fn signed_in(app: &Application, google: &Google, person: &Person) -> TestResponse {
    let response = sign_in_with(app, google, LOCAL, person, |_| ()).await;
    response.assert_redirect_to("/admin");
    response
}

async fn audited(action: AdminAction) -> laravel::Result<Vec<AdminAuditRecord>> {
    db::using_connection(ADMIN_CONNECTION, async {
        AdminAuditRecord::query()
            .filter(AdminAuditRecord::action.eq(action))
            .get()
            .await
    })
    .await
}

async fn reason_of(record: i64) -> laravel::Result<Option<String>> {
    db::using_connection(ADMIN_CONNECTION, async {
        Ok(AdminAuditReason::query()
            .filter(AdminAuditReason::record_id.eq(record))
            .first()
            .await?
            .map(|row| row.reason))
    })
    .await
}

fn one() -> VerenigingId {
    serde_json::from_str("1").expect("an id")
}

#[laravel::test]
async fn a_local_server_serves_the_dashboard_under_admin(app: Application) {
    app.get("/admin/sign-in")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/SignIn")
        .equals("enabled", false)
        .equals("base", "/admin");
    app.get("/admin").await.assert_redirect_to("/admin/sign-in");
    app.get("/admin/verenigingen/1")
        .await
        .assert_redirect_to("/admin/sign-in");
    app.get("/admin/documenten").await.assert_not_found();
    // Without the Workspace settings, sign-in is off: both ends lead back to the page that says so.
    app.get("/admin/auth/google/redirect")
        .await
        .assert_redirect_to("/admin/sign-in");
    app.get("/auth/google/callback?state=s&code=c")
        .await
        .assert_redirect_to("/admin/sign-in");
    // The dashboard's pages are only under /admin; the app's own pages stay where they are.
    app.get("/auth/google/redirect").await.assert_not_found();
    app.get("/sign-in")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/SignIn");
}

#[laravel::test]
async fn its_own_host_serves_the_dashboard_and_nothing_else(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_own_host", 4, &HOST_MODE, async |app| {
        let admin = "http://admin.localhost";
        app.get(format!("{admin}/sign-in"))
            .await
            .assert_ok()
            .assert_inertia()
            .component("Admin/SignIn")
            .equals("enabled", true)
            .equals("base", "");
        for page in [
            "/home",
            "/boekingen",
            "/documenten",
            "/settings/users",
            "/v/v-1",
            "/api/version",
            "/admin/sign-in",
        ] {
            app.get(format!("{admin}{page}")).await.assert_not_found();
        }
        // On the app's host, the dashboard's routes do not exist.
        for page in [
            "/auth/google/redirect",
            "/auth/google/callback",
            "/verenigingen/1",
            "/admin/sign-in",
        ] {
            app.get(page).await.assert_not_found();
        }

        let google = Google::new();
        let response = sign_in_with(
            app,
            &google,
            (
                "http://admin.localhost/auth/google/redirect",
                "http://admin.localhost/auth/google/callback",
            ),
            &SUPPORTER,
            |_| (),
        )
        .await;
        response.assert_redirect_to("http://admin.localhost/");
        app.get(format!("{admin}/"))
            .with_cookies_from(&response)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Admin/Verenigingen");
        // The admin session reaches no page of a vereniging, wherever its cookie is sent.
        app.get(format!("{admin}/home"))
            .with_cookies_from(&response)
            .await
            .assert_not_found();
        app.get("/home")
            .with_cookies_from(&response)
            .await
            .assert_redirect_to("/sign-in");

        Ok(())
    })
    .await
}

#[laravel::test]
async fn google_is_sent_the_checks_of_the_flow(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_flow_parameters", 2, &SIGN_IN, async |app| {
        let started = app.get("/admin/auth/google/redirect").await;
        let params = sent_to_google(&started);
        assert_eq!(param(&params, "client_id"), CLIENT_ID);
        assert_eq!(param(&params, "response_type"), "code");
        assert_eq!(param(&params, "code_challenge_method"), "S256");
        assert_eq!(param(&params, "hd"), "openhospi.nl");
        assert!(param(&params, "redirect_uri").ends_with("/auth/google/callback"));
        assert!(!param(&params, "redirect_uri").contains("/admin/"));
        assert_eq!(
            param(&params, "scope"),
            "openid email profile https://www.googleapis.com/auth/cloud-identity.groups.readonly"
        );
        assert_ne!(param(&params, "state"), param(&params, "nonce"));

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_member_of_an_admin_group_signs_in_and_nothing_of_google_is_kept(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_sign_in", 4, &SIGN_IN, async |app| {
        let google = Google::new();
        let started = app.get("/admin/auth/google/redirect").await;
        let params = sent_to_google(&started);
        let claims = Google::claims(&BOARD_MEMBER, param(&params, "nonce"));
        let http = google.answer(google.sign(&claims), BOARD_MEMBER.groups);
        let response = app
            .get(format!(
                "/auth/google/callback?state={}&code=synthetic-code",
                param(&params, "state")
            ))
            .with_cookies_from(&started)
            .await;
        response.assert_redirect_to("/admin");

        // The groups are read once, with the person's own token, for security groups only.
        http.assert_sent(|request| {
            request
                .url()
                .starts_with("https://cloudidentity.googleapis.com/v1/groups/-/memberships:searchDirectGroups?")
                && request.has_header("authorization", "Bearer synthetic-access")
                && request.url().contains("groups.security")
        });
        http.assert_sent(|request| {
            request.url() == "https://oauth2.googleapis.com/token" && request.data()["code_verifier"].is_string()
        });

        let page = app.get("/admin").with_cookies_from(&response).await;
        let props = page.assert_ok().assert_inertia();
        props
            .component("Admin/Verenigingen")
            .equals("admin.email", "bestuur@openhospi.nl")
            .equals("admin.role", "bestuur");
        // No token and no Google id reach the page.
        let body = page.text();
        assert!(!body.contains("synthetic-access") && !body.contains("\"1002\""));

        let records = audited(AdminAction::SignedIn).await?;
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].actor, "1002");
        assert_eq!(records[0].role, AdminRole::Bestuur);
        // The same callback works once.
        app.get(format!(
            "/auth/google/callback?state={}&code=synthetic-code",
            param(&params, "state")
        ))
        .with_cookies_from(&started)
        .await
        .assert_redirect_to("/admin/sign-in");

        Ok(())
    })
    .await
}

#[laravel::test]
async fn every_refused_account_gets_the_same_message(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_refusals", 2, &SIGN_IN, async |app| {
        let google = Google::new();
        let outsider = Person {
            hd: Some("opencash.nl"),
            ..SUPPORTER
        };
        let personal = Person { hd: None, ..SUPPORTER };
        let unverified = Person {
            verified: false,
            ..SUPPORTER
        };
        let no_group = Person {
            groups: &["another-group@opencash.nl"],
            ..SUPPORTER
        };
        type Edit = fn(&mut Value);
        let untouched: Edit = |_| ();
        let cases: [(&str, &Person, Edit); 10] = [
            ("another Workspace", &outsider, untouched),
            ("a personal account", &personal, untouched),
            ("an unverified address", &unverified, untouched),
            ("no admin group", &no_group, untouched),
            ("another audience", &SUPPORTER, |claims| {
                claims["aud"] = json!("another-client")
            }),
            ("another issuer", &SUPPORTER, |claims| {
                claims["iss"] = json!("https://issuer.example.test");
            }),
            ("an expired token", &SUPPORTER, |claims| claims["exp"] = json!(1)),
            ("a token from the future", &SUPPORTER, |claims| {
                claims["iat"] = json!(laravel::now().timestamp().as_second() + 600);
            }),
            ("another nonce", &SUPPORTER, |claims| {
                claims["nonce"] = json!("replayed")
            }),
            ("no nonce", &SUPPORTER, |claims| {
                claims.as_object_mut().expect("claims").remove("nonce");
            }),
        ];
        for (case, person, edit) in cases {
            let response = sign_in_with(app, &google, LOCAL, person, edit).await;
            response.assert_redirect_to("/admin/sign-in");
            // One message for every refusal, whatever check failed.
            app.get("/admin/sign-in")
                .with_cookies_from(&response)
                .await
                .assert_inertia()
                .flash("signIn", "refused");
            app.get("/admin")
                .with_cookies_from(&response)
                .await
                .assert_redirect_to("/admin/sign-in");
            assert!(audited(AdminAction::SignedIn).await?.is_empty(), "{case}");
        }

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_token_signed_by_another_key_is_refused(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_forged_token", 2, &SIGN_IN, async |app| {
        let google = Google::new();
        let forger = Google::new();
        let started = app.get("/admin/auth/google/redirect").await;
        let params = sent_to_google(&started);
        let forged = forger.sign(&Google::claims(&BOARD_MEMBER, param(&params, "nonce")));
        let _google = google.answer(forged, BOARD_MEMBER.groups);
        app.get(format!(
            "/auth/google/callback?state={}&code=c",
            param(&params, "state")
        ))
        .with_cookies_from(&started)
        .await
        .assert_redirect_to("/admin/sign-in");
        // A callback that names another state matches no sign-in of the session.
        let started = app.get("/admin/auth/google/redirect").await;
        app.get("/auth/google/callback?state=guessed&code=c")
            .with_cookies_from(&started)
            .await
            .assert_redirect_to("/admin/sign-in");
        assert!(audited(AdminAction::SignedIn).await?.is_empty());

        Ok(())
    })
    .await
}

#[laravel::test]
async fn support_reads_and_only_the_bestuur_decides(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_roles", 4, &SIGN_IN, async |app| {
        let google = Google::new();
        let support = signed_in(app, &google, &SUPPORTER).await;
        app.get("/admin")
            .with_cookies_from(&support)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("pending.0.name", "V");
        let show = app.get("/admin/verenigingen/1").with_cookies_from(&support).await;
        let page = show.assert_ok().assert_inertia();
        // Metadata only: name, link, status and counters; no ledger figure, document or key.
        let vereniging = page.prop("vereniging").cloned().expect("a vereniging");
        let mut keys: Vec<&str> = vereniging
            .as_object()
            .expect("an object")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            ["documents", "id", "journal_entries", "name", "slug", "status", "users"]
        );
        assert_eq!(audited(AdminAction::VerenigingViewed).await?.len(), 1);

        app.post("/admin/verenigingen/1/suspension")
            .with_cookies_from(&support)
            .await
            .assert_forbidden();
        app.post("/admin/verenigingen/1/deletion")
            .with_cookies_from(&support)
            .json(json!({ "no_preservation_order": true }))
            .await
            .assert_forbidden();
        // The role is checked before the input, so support learns nothing from a validation error.
        app.post("/admin/verenigingen/1/deletion")
            .with_cookies_from(&support)
            .await
            .assert_forbidden();
        assert!(audited(AdminAction::VerenigingSuspended).await?.is_empty());
        assert!(audited(AdminAction::DeletionStarted).await?.is_empty());

        let bestuur = signed_in(app, &google, &BOARD_MEMBER).await;
        // A suspension needs a reason, as a lift does.
        for reason in [json!({}), json!({ "reason": "" }), json!({ "reason": "x".repeat(501) })] {
            app.post("/admin/verenigingen/1/suspension")
                .with_cookies_from(&bestuur)
                .json(reason)
                .await
                .assert_invalid(&["reason"]);
        }
        assert!(audited(AdminAction::VerenigingSuspended).await?.is_empty());
        app.post("/admin/verenigingen/1/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "Onbetaalde rekening" }))
            .await
            .assert_redirect_to("/admin/verenigingen/1");
        let status = one()
            .scope(async || Vereniging::query().first_or_fail().await)
            .await?
            .status;
        assert_eq!(status, VerenigingStatus::Suspended);
        let other = VerenigingId::from(2)
            .scope(async || Vereniging::query().first_or_fail().await)
            .await?
            .status;
        assert_eq!(other, VerenigingStatus::Pending, "another vereniging is untouched");
        // Suspending again records nothing new.
        app.post("/admin/verenigingen/1/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "Nogmaals" }))
            .await
            .assert_redirect_to("/admin/verenigingen/1");
        assert_eq!(audited(AdminAction::VerenigingSuspended).await?.len(), 1);

        // NOTE: docs/ARCHITECTURE.md 4.14: no deletion without the check for a preservation order.
        app.post("/admin/verenigingen/2/deletion")
            .with_cookies_from(&bestuur)
            .json(json!({ "no_preservation_order": false }))
            .await
            .assert_invalid(&["no_preservation_order"]);
        assert!(audited(AdminAction::DeletionStarted).await?.is_empty());
        app.post("/admin/verenigingen/2/deletion")
            .with_cookies_from(&bestuur)
            .json(json!({ "no_preservation_order": true }))
            .await
            .assert_redirect_to("/admin/verenigingen/2");
        let started = audited(AdminAction::DeletionStarted).await?;
        assert_eq!(started.len(), 1);
        assert_eq!(started[0].vereniging_id, Some(VerenigingId::from(2)));
        app.get("/admin/verenigingen/2")
            .with_cookies_from(&bestuur)
            .await
            .assert_inertia()
            .satisfies("deletionStartedAt", |at: String| !at.is_empty());

        app.post("/admin/verenigingen/999/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "Onbekend" }))
            .await
            .assert_not_found();

        Ok(())
    })
    .await
}

async fn status_of(vereniging: VerenigingId) -> laravel::Result<VerenigingStatus> {
    Ok(vereniging
        .scope(async || Vereniging::query().first_or_fail().await)
        .await?
        .status)
}

#[laravel::test]
async fn the_bestuur_lifts_a_suspension_to_the_status_before_it(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_lift", 4, &SIGN_IN, async |app| {
        let active = one();
        active
            .scope(async || {
                let mut row = Vereniging::find_or_fail(active).await?;
                update!(row {
                    status: VerenigingStatus::Active
                })
                .await
                .map(drop)
            })
            .await?;
        let pending = VerenigingId::from(2);
        let google = Google::new();
        let bestuur = signed_in(app, &google, &BOARD_MEMBER).await;
        for id in [1, 2] {
            app.post(format!("/admin/verenigingen/{id}/suspension"))
                .with_cookies_from(&bestuur)
                .json(json!({ "reason": "Onbetaalde rekening" }))
                .await
                .assert_redirect_to(format!("/admin/verenigingen/{id}"));
        }
        assert_eq!(status_of(active).await?, VerenigingStatus::Suspended);
        assert_eq!(status_of(pending).await?, VerenigingStatus::Suspended);

        // NOTE: docs/ARCHITECTURE.md 4.1 and 4.4: only the bestuur lifts a suspension.
        let support = signed_in(app, &google, &SUPPORTER).await;
        app.delete("/admin/verenigingen/1/suspension")
            .with_cookies_from(&support)
            .json(json!({ "reason": "Betaald" }))
            .await
            .assert_forbidden();
        assert_eq!(status_of(active).await?, VerenigingStatus::Suspended);

        app.delete("/admin/verenigingen/1/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "" }))
            .await
            .assert_invalid(&["reason"]);
        app.delete("/admin/verenigingen/1/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "x".repeat(501) }))
            .await
            .assert_invalid(&["reason"]);
        assert!(audited(AdminAction::SuspensionLifted).await?.is_empty());
        assert_eq!(status_of(active).await?, VerenigingStatus::Suspended);

        for id in [1, 2] {
            app.delete(format!("/admin/verenigingen/{id}/suspension"))
                .with_cookies_from(&bestuur)
                .json(json!({ "reason": "Het bestuur heeft de zaak opgehelderd." }))
                .await
                .assert_redirect_to(format!("/admin/verenigingen/{id}"));
        }
        assert_eq!(status_of(active).await?, VerenigingStatus::Active);
        assert_eq!(status_of(pending).await?, VerenigingStatus::Pending);
        let lifted = audited(AdminAction::SuspensionLifted).await?;
        assert_eq!(lifted.len(), 2);
        assert_eq!(lifted[0].actor, BOARD_MEMBER.sub);
        assert_eq!(lifted[0].role, AdminRole::Bestuur);
        assert_eq!(lifted[0].vereniging_id, Some(active));
        assert_eq!(
            reason_of(lifted[0].id).await?.as_deref(),
            Some("Het bestuur heeft de zaak opgehelderd.")
        );

        // Lifting what is not suspended records nothing; an unknown vereniging is not found.
        app.delete("/admin/verenigingen/1/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "Nogmaals" }))
            .await
            .assert_redirect_to("/admin/verenigingen/1");
        assert_eq!(audited(AdminAction::SuspensionLifted).await?.len(), 2);
        app.delete("/admin/verenigingen/999/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "Onbekend" }))
            .await
            .assert_not_found();

        // A second suspension and lift start from the status the first lift restored.
        app.post("/admin/verenigingen/1/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "Opnieuw onbetaald" }))
            .await
            .assert_redirect_to("/admin/verenigingen/1");
        app.delete("/admin/verenigingen/1/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "Opnieuw opgehelderd" }))
            .await
            .assert_redirect_to("/admin/verenigingen/1");
        assert_eq!(status_of(active).await?, VerenigingStatus::Active);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn an_admin_session_ends_when_idle_and_on_sign_out(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_session", 2, &SIGN_IN, async |app| {
        let google = Google::new();
        let session = signed_in(app, &google, &SUPPORTER).await;
        app.get("/admin").with_cookies_from(&session).await.assert_ok();
        // The tenant pages refuse the admin session: it names no vereniging and no user.
        app.get("/home")
            .with_cookies_from(&session)
            .await
            .assert_redirect_to("/sign-in");
        app.travel(16.minutes());
        app.get("/admin")
            .with_cookies_from(&session)
            .await
            .assert_redirect_to("/admin/sign-in");

        let session = signed_in(app, &google, &SUPPORTER).await;
        app.delete("/admin/sign-in")
            .with_cookies_from(&session)
            .await
            .assert_redirect_to("/admin/sign-in");
        app.get("/admin")
            .with_cookies_from(&session)
            .await
            .assert_redirect_to("/admin/sign-in");
        assert_eq!(audited(AdminAction::SignedOut).await?.len(), 1);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_admin_user_reads_metadata_and_appends_to_its_log_only(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_database_user", 2, &[], async |_| {
        let as_admin = async |statement: &'static str| {
            db::using_connection(ADMIN_CONNECTION, async {
                db::transaction(async |tx| tx.query(statement).unprepared().await.map(drop)).await
            })
            .await
            .err()
            .map(|error| error.to_string())
        };
        // NOTE: tenant-isolation-and-encryption.md: the admin user reads no ledger, document, key or
        // person table, through any statement.
        for statement in [
            "SELECT * FROM verenigingen",
            "SELECT * FROM users",
            "SELECT * FROM data_keys",
            "SELECT * FROM journal_entries",
            "SELECT * FROM journal_lines",
            "SELECT * FROM accounts",
            "SELECT * FROM documents",
            "SELECT * FROM audit_records",
            "SELECT * FROM bank_lines",
            "SELECT * FROM sessions",
            "UPDATE verenigingen SET status = 'active'",
            "SET ROLE opencash",
            "UPDATE admin_audit_records SET actor = 'x'",
            "DELETE FROM admin_audit_records",
            "INSERT INTO admin_audit_records (actor, role, action, vereniging_id, seq, hash) VALUES ('x', 'bestuur', 'signed_in', NULL, 1, '')",
        ] {
            let refused = as_admin(statement).await.unwrap_or_else(|| panic!("{statement} ran"));
            assert!(
                refused.contains("permission denied") || refused.contains("append-only"),
                "{statement}: {refused}"
            );
        }
        // A setting the app's policies read gives the admin user nothing either.
        assert!(as_admin("SELECT set_config('opencash.vereniging_id', '1', true); SELECT * FROM journal_entries").await.is_some());
        // The database refuses a decision of the bestuur by the support role.
        let refused = as_admin(
            "INSERT INTO admin_audit_records (actor, role, action, vereniging_id) VALUES ('x', 'support', 'vereniging_suspended', 1)",
        )
        .await
        .expect("refused");
        assert!(refused.contains("admin_audit_records_decision_check"), "{refused}");
        let refused = as_admin(
            "INSERT INTO admin_audit_records (actor, role, action, vereniging_id) VALUES ('x', 'support', 'suspension_lifted', 1)",
        )
        .await
        .expect("refused");
        assert!(refused.contains("admin_audit_records_decision_check"), "{refused}");
        // A suspension and a lift need a reason beside them when the transaction commits, and no
        // other action carries one.
        for (statement, why) in [
            (
                "INSERT INTO admin_audit_records (actor, role, action, vereniging_id) VALUES ('x', 'bestuur', 'vereniging_suspended', 1)",
                "needs a reason",
            ),
            (
                "INSERT INTO admin_audit_records (actor, role, action, vereniging_id) VALUES ('x', 'bestuur', 'vereniging_suspended', 1);
                 INSERT INTO admin_audit_reasons (record_id, reason) VALUES (currval('admin_audit_records_id_seq'), '  ')",
                "admin_audit_reasons_reason_check",
            ),
            (
                "INSERT INTO admin_audit_records (actor, role, action) VALUES ('x', 'support', 'signed_in');
                 INSERT INTO admin_audit_reasons (record_id, reason) VALUES (currval('admin_audit_records_id_seq'), 'r')",
                "only a suspension or its lift carries a reason",
            ),
        ] {
            let refused = as_admin(statement).await.unwrap_or_else(|| panic!("{statement} ran"));
            assert!(refused.contains(why), "{statement}: {refused}");
        }
        // The database refuses to lift what is not suspended, such as a vereniging still pending.
        let refused = as_admin(
            "INSERT INTO admin_audit_records (actor, role, action, vereniging_id) VALUES ('x', 'bestuur', 'suspension_lifted', 1);
             INSERT INTO admin_audit_reasons (record_id, reason) VALUES (currval('admin_audit_records_id_seq'), 'r')",
        )
        .await
        .expect("refused");
        assert!(refused.contains("not suspended"), "{refused}");
        // The admin user never changes or erases a reason; nor reads or writes the app's user one.
        for statement in [
            "UPDATE admin_audit_reasons SET reason = 'x'",
            "DELETE FROM admin_audit_reasons",
        ] {
            let refused = as_admin(statement).await.unwrap_or_else(|| panic!("{statement} ran"));
            assert!(refused.contains("permission denied"), "{statement}: {refused}");
        }

        let (views, counts) = db::using_connection(ADMIN_CONNECTION, async {
            let views = db::query!("SELECT count(*) FROM admin_verenigingen").scalar::<i64>().await?;
            let counts = db::query!("SELECT users FROM admin_verenigingen WHERE id = 1").scalar::<i64>().await?;
            Ok::<_, laravel::Error>((views, counts))
        })
        .await?;
        assert_eq!(views, Some(2));
        let users = one()
            .scope(async || db::query!("SELECT count(*) FROM users").scalar::<i64>().await)
            .await?;
        assert_eq!(counts, users);

        // The app's own user cannot read or write the admin area.
        for statement in [
            "SET LOCAL ROLE opencash; SELECT * FROM admin_audit_records",
            "SET LOCAL ROLE opencash; SELECT * FROM admin_verenigingen",
            "SET LOCAL ROLE opencash; SELECT * FROM admin_audit_reasons",
            "SET LOCAL ROLE opencash; INSERT INTO admin_audit_records (actor, role, action) VALUES ('x', 'support', 'signed_in')",
        ] {
            let refused = db::transaction(async |tx| tx.query(statement).unprepared().await.map(drop))
                .await
                .unwrap_err();
            assert!(refused.to_string().contains("permission denied"), "{statement}: {refused}");
        }

        Ok(())
    })
    .await
}

/// Counts the records of the admin log whose hash does not follow from the record before it.
pub(super) async fn broken_links() -> laravel::Result<Option<i64>> {
    db::using_connection(ADMIN_CONNECTION, async {
        db::query!(
            "SELECT count(*) FROM admin_audit_records r
             LEFT JOIN admin_audit_records p ON p.seq = r.seq - 1
             WHERE r.hash <> admin_audit_hash(p.hash, r)"
        )
        .scalar::<i64>()
        .await
    })
    .await
}

#[laravel::test]
async fn the_admin_log_is_a_chain(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_log_chain", 2, &SIGN_IN, async |app| {
        let google = Google::new();
        let session = signed_in(app, &google, &SUPPORTER).await;
        app.get("/admin/verenigingen/1")
            .with_cookies_from(&session)
            .await
            .assert_ok();
        assert_eq!(broken_links().await?, Some(0));
        let seqs = db::using_connection(ADMIN_CONNECTION, async {
            db::query!("SELECT seq FROM admin_audit_records ORDER BY seq")
                .select_as::<i64>()
                .await
        })
        .await?;
        assert_eq!(seqs, [1, 2]);

        Ok(())
    })
    .await
}

// NOTE: AVG art. 17 and reliability.md: a chained record holds ids only, so erasing the free-text
// reason beside it leaves every link of the chain whole.
#[laravel::test]
async fn a_reason_is_erased_and_the_chain_holds(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_reason_erased", 2, &SIGN_IN, async |app| {
        let google = Google::new();
        let bestuur = signed_in(app, &google, &BOARD_MEMBER).await;
        app.post("/admin/verenigingen/1/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "Synthetische reden met een naam" }))
            .await
            .assert_redirect_to("/admin/verenigingen/1");
        let suspended = audited(AdminAction::VerenigingSuspended).await?;
        assert_eq!(suspended.len(), 1);
        assert_eq!(
            reason_of(suspended[0].id).await?.as_deref(),
            Some("Synthetische reden met een naam")
        );
        // The chained record holds no column with the reason.
        let columns = db::query!(
            "SELECT column_name::text FROM information_schema.columns
             WHERE table_name = 'admin_audit_records' ORDER BY ordinal_position"
        )
        .select_as::<String>()
        .await?;
        assert_eq!(
            columns,
            ["id", "seq", "at", "actor", "role", "action", "vereniging_id", "hash"]
        );
        assert_eq!(broken_links().await?, Some(0));

        db::transaction(async |tx| {
            tx.query("SET LOCAL ROLE opencash_owner; DELETE FROM admin_audit_reasons")
                .unprepared()
                .await
                .map(drop)
        })
        .await?;
        assert_eq!(reason_of(suspended[0].id).await?, None);
        assert_eq!(audited(AdminAction::VerenigingSuspended).await?.len(), 1);
        assert_eq!(broken_links().await?, Some(0));

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_rejected_vereniging_is_not_suspended(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_rejected", 2, &SIGN_IN, async |app| {
        let rejected = VerenigingId::from(2);
        rejected
            .scope(async || {
                let mut row = Vereniging::find_or_fail(rejected).await?;
                update!(row {
                    status: VerenigingStatus::Rejected
                })
                .await
                .map(drop)
            })
            .await?;
        let google = Google::new();
        let bestuur = signed_in(app, &google, &BOARD_MEMBER).await;
        app.post("/admin/verenigingen/2/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "Onbetaalde rekening" }))
            .await
            .assert_status(409);
        assert!(audited(AdminAction::VerenigingSuspended).await?.is_empty());

        // The database refuses it too, whoever writes the record.
        let refused = db::using_connection(ADMIN_CONNECTION, async {
            db::transaction(async |tx| {
                tx.query(
                    "INSERT INTO admin_audit_records (actor, role, action, vereniging_id) VALUES ('x', 'bestuur', 'vereniging_suspended', 2);
                     INSERT INTO admin_audit_reasons (record_id, reason) VALUES (currval('admin_audit_records_id_seq'), 'r')",
                )
                .unprepared()
                .await
                .map(drop)
            })
            .await
        })
        .await
        .expect_err("refused");
        assert!(refused.to_string().contains("rejected"), "{refused}");
        assert_eq!(status_of(rejected).await?, VerenigingStatus::Rejected);

        Ok(())
    })
    .await
}

#[test]
#[should_panic(expected = "ADMIN_HOST must name the admin dashboard's host outside APP_ENV=local")]
fn a_server_without_an_admin_host_refuses_to_start() {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            (
                "DB_REKEY_URL",
                "postgres://opencash_rekey@db.example.test/opencash?sslmode=verify-full",
            ),
            (
                "DB_ADMIN_URL",
                "postgres://opencash_admin@db.example.test/opencash?sslmode=verify-full",
            ),
            ("OPENBAO_ADDR", "https://openbao.example.test:8200"),
            ("OPENBAO_TOKEN", "t"),
        ])
        .create();
}

#[test]
#[should_panic(expected = "needs DB_ADMIN_URL outside APP_ENV=local or testing")]
fn a_server_needs_the_admin_users_own_url() {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            (
                "DATABASE_URL",
                "postgres://opencash@db.example.test/opencash?sslmode=verify-full",
            ),
            (
                "DB_REKEY_URL",
                "postgres://opencash_rekey@db.example.test/opencash?sslmode=verify-full",
            ),
            ("ADMIN_HOST", "admin.example.test"),
            ("OPENBAO_ADDR", "https://openbao.example.test:8200"),
            ("OPENBAO_TOKEN", "t"),
        ])
        .create();
}
