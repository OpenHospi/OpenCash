// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Where the dashboard is served, its sign-in through Google, and its session.

use super::*;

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
