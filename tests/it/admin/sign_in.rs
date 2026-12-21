// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Where the dashboard is served, its sign-in through Google, and its session.

use super::*;
use crate::log::capture;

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
            "/invitations/1",
            "/api/version",
            "/admin/sign-in",
            "/oauth/authorize",
            "/.well-known/oauth-authorization-server",
            "/.well-known/oauth-protected-resource",
            "/.well-known/oauth-protected-resource/mcp",
        ] {
            app.get(format!("{admin}{page}")).await.assert_not_found();
        }
        // NOTE: docs/ARCHITECTURE.md 4.15: the MCP server and its authorization server live on the
        // app's host alone.
        for endpoint in ["/mcp", "/oauth/token", "/oauth/revoke", "/oauth/authorize"] {
            app.post(format!("{admin}{endpoint}")).await.assert_not_found();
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

        // Google is asked, with the person's own token, for the bestuur group and then whether the
        // person is its direct member; a bestuur member is never asked about support.
        // NOTE: Cloud Identity API v1 groups.lookup (`groupKey.id`, the group's address) and
        // groups.memberships.lookup (`memberKey.id`, the member's address).
        http.assert_sent(|request| {
            request.url()
                == "https://cloudidentity.googleapis.com/v1/groups:lookup\
                    ?groupKey.id=opencash-admin-bestuur%40opencash.nl"
                && request.has_header("authorization", "Bearer synthetic-access")
        });
        http.assert_sent(|request| {
            request.url()
                == "https://cloudidentity.googleapis.com/v1/groups/bestuur/memberships:lookup\
                    ?memberKey.id=bestuur%40openhospi.nl"
                && request.has_header("authorization", "Bearer synthetic-access")
        });
        http.assert_not_sent(|request| request.url().contains("support"));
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
        let cases: [(&str, &Person, Edit); 13] = [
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
            // NOTE: OIDC Core 1.0 section 3.1.3.7: an `azp` that is present names this client, also
            // with one audience.
            ("another authorized party", &SUPPORTER, |claims| {
                claims["azp"] = json!("another-client");
            }),
            ("a token issued long ago", &SUPPORTER, |claims| {
                claims["iat"] = json!(laravel::now().timestamp().as_second() - 3600);
            }),
            // OIDC Core 1.0 section 3.1.3.7 item 2: the issuer matches exactly.
            ("the issuer without its scheme", &SUPPORTER, |claims| {
                claims["iss"] = json!("accounts.google.com");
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

// NOTE: Google AIP-193 "Errors": a refusal carries its status, an ErrorInfo reason and a message;
// the log keeps those three with every address masked, so a disabled API, a refused query and a
// non-member can be told apart.
#[laravel::test]
async fn groups_google_does_not_give_have_their_own_message_and_log_line(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_groups_unread", 2, &SIGN_IN, async |app| {
        let google = Google::new();
        let disabled = client::response().status(403).json(json!({
            "error": {
                "code": 403,
                "message": "Cloud Identity API has not been used in project 12345 before or it is disabled.",
                "status": "PERMISSION_DENIED",
                "details": [{
                    "@type": "type.googleapis.com/google.rpc.ErrorInfo",
                    "reason": "SERVICE_DISABLED",
                    "domain": "googleapis.com",
                }],
            }
        }));
        let invalid = client::response().status(400).json(json!({
            "error": {
                "code": 400,
                "message": "Invalid query: member_key_id == 'bestuur@openhospi.nl' is not supported.",
                "status": "INVALID_ARGUMENT",
            }
        }));
        let missing = client::response().status(404).json(json!({
            "error": { "code": 404, "message": "Group does not exist.", "status": "NOT_FOUND" }
        }));
        let cases: [(client::FakeResponse, &str); 4] = [
            (missing, "status 404, reason NOT_FOUND, message Group does not exist."),
            (
                disabled,
                "status 403, reason SERVICE_DISABLED, message Cloud Identity API has not been used in project 12345",
            ),
            (
                invalid,
                "status 400, reason INVALID_ARGUMENT, message Invalid query: member_key_id == <e-mail> is not supported.",
            ),
            (client::response().json(json!(["no", "groups"])), "an unreadable answer"),
        ];
        for (groups, logged) in cases {
            let started = app.get("/admin/auth/google/redirect").await;
            let params = sent_to_google(&started);
            let claims = Google::claims(&BOARD_MEMBER, param(&params, "nonce"));
            let _google = google.answer_groups(google.sign(&claims), groups);
            let (lines, response) = capture(
                app.get(format!(
                    "/auth/google/callback?state={}&code=synthetic-code",
                    param(&params, "state")
                ))
                .with_cookies_from(&started),
            )
            .await;
            response.assert_redirect_to("/admin/sign-in");
            app.get("/admin/sign-in")
                .with_cookies_from(&response)
                .await
                .assert_inertia()
                .flash("signIn", "groups");
            assert!(lines.contains(logged), "{lines}");
            for kept_out in ["synthetic-access", "synthetic-code", BOARD_MEMBER.email] {
                assert!(!lines.contains(kept_out), "the log holds a value it must not: {lines}");
            }
        }
        assert!(audited(AdminAction::SignedIn).await?.is_empty());

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_refused_token_request_logs_googles_status_and_reason(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_token_refused", 2, &SIGN_IN, async |app| {
        let started = app.get("/admin/auth/google/redirect").await;
        let params = sent_to_google(&started);
        let _google = client::fake()
            .with(
                "oauth2.googleapis.com/token",
                client::response()
                    .status(400)
                    .json(json!({ "error": "invalid_grant", "error_description": "Bad Request" })),
            )
            .prevent_stray_requests();
        let (lines, response) = capture(
            app.get(format!(
                "/auth/google/callback?state={}&code=synthetic-code",
                param(&params, "state")
            ))
            .with_cookies_from(&started),
        )
        .await;
        response.assert_redirect_to("/admin/sign-in");
        app.get("/admin/sign-in")
            .with_cookies_from(&response)
            .await
            .assert_inertia()
            .flash("signIn", "refused");
        // NOTE: RFC 6749 section 5.2: the status and the `error` code are logged, never the
        // `error_description`.
        assert!(
            lines.contains("an issuer refused the code status=400 error=invalid_grant"),
            "{lines}"
        );
        for kept_out in ["synthetic-code", "Bad Request"] {
            assert!(!lines.contains(kept_out), "{lines}");
        }

        Ok(())
    })
    .await
}

// NOTE: OWASP ASVS 5.0 15.2.2: an answer of Google is read within a size cap, the token answer, the
// JWKS and Cloud Identity's alike; a longer one signs no one in.
#[laravel::test]
async fn an_oversized_answer_of_google_is_refused(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_oversized", 2, &SIGN_IN, async |app| {
        let google = Google::new();
        let padding = " ".repeat(9 * 1024 * 1024);
        for (endpoint, flash) in [
            ("oauth2.googleapis.com/token", "unavailable"),
            ("www.googleapis.com/oauth2/v3/certs", "unavailable"),
            ("cloudidentity.googleapis.com/*", "groups"),
        ] {
            let started = app.get("/admin/auth/google/redirect").await;
            let params = sent_to_google(&started);
            let id_token = google.sign(&Google::claims(&BOARD_MEMBER, param(&params, "nonce")));
            let answers = [
                (
                    "oauth2.googleapis.com/token",
                    client::response().json(json!({
                        "access_token": "synthetic-access",
                        "id_token": id_token,
                        "token_type": "Bearer",
                    })),
                ),
                (
                    "www.googleapis.com/oauth2/v3/certs",
                    client::response().json(google.jwks()),
                ),
                (
                    "cloudidentity.googleapis.com/*",
                    client::response().json(json!({ "name": "groups/bestuur" })),
                ),
            ];
            let mut fake = client::fake();
            for (pattern, answer) in answers {
                fake = if pattern == endpoint {
                    fake.with(pattern, client::response().body(format!("{padding}{{}}")))
                } else {
                    fake.with(pattern, answer)
                };
            }
            let _google = fake.prevent_stray_requests();
            let response = app
                .get(format!(
                    "/auth/google/callback?state={}&code=synthetic-code",
                    param(&params, "state")
                ))
                .with_cookies_from(&started)
                .await;
            response.assert_redirect_to("/admin/sign-in");
            app.get("/admin/sign-in")
                .with_cookies_from(&response)
                .await
                .assert_inertia()
                .flash("signIn", flash);
        }
        assert!(audited(AdminAction::SignedIn).await?.is_empty());

        Ok(())
    })
    .await
}

// NOTE: OWASP ASVS 5.0 15.2.2: an answer of Google is read within a size cap, so one past it is
// no answer at all.
#[laravel::test]
async fn an_answer_of_google_past_the_size_cap_is_no_answer(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_answer_too_large", 2, &SIGN_IN, async |app| {
        let started = app.get("/admin/auth/google/redirect").await;
        let params = sent_to_google(&started);
        let _google = client::fake()
            .with(
                "oauth2.googleapis.com/token",
                client::response().body(" ".repeat(65 * 1024)),
            )
            .prevent_stray_requests();
        let response = app
            .get(format!(
                "/auth/google/callback?state={}&code=synthetic-code",
                param(&params, "state")
            ))
            .with_cookies_from(&started)
            .await;
        response.assert_redirect_to("/admin/sign-in");
        app.get("/admin/sign-in")
            .with_cookies_from(&response)
            .await
            .assert_inertia()
            .flash("signIn", "unavailable");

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

// NOTE: ASVS 5.0 7.3.2 and docs/ARCHITECTURE.md 4.4 (#418): an admin session ends 2 hours after the
// sign-in however active it is, so a removal from a Workspace group takes effect within that time.
#[laravel::test]
async fn an_active_admin_session_ends_after_two_hours(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_session_absolute", 2, &SIGN_IN, async |app| {
        let google = Google::new();
        let session = signed_in(app, &google, &SUPPORTER).await;
        // A request every 14 minutes keeps the session inside the idle limit up to 112 minutes.
        for _ in 0..8 {
            app.travel(14.minutes());
            app.get("/admin").with_cookies_from(&session).await.assert_ok();
        }
        app.travel(9.minutes());
        app.get("/admin")
            .with_cookies_from(&session)
            .await
            .assert_redirect_to("/admin/sign-in");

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
            ("ADMIN_NOTIFY_ADDRESS", "team@example.test"),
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
