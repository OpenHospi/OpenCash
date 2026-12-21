// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The three hosts of one server: the public site, the vereniging's app and the admin dashboard
//! (owner, 2026-12-20, #1243).

use laravel::testing::prelude::*;

use crate::database::with_own_database;

const SITE: &str = "http://opencash.localhost";
const APP: &str = "http://app.opencash.localhost";
const ADMIN: &str = "http://admin.opencash.localhost";
const HOSTS: [(&str, &str); 3] = [
    ("SITE_URL", SITE),
    ("APP_URL", APP),
    ("ADMIN_HOST", "admin.opencash.localhost"),
];

/// Pages of the vereniging's app, each a route that answers a guest without a redirect elsewhere.
const APP_PAGES: [&str; 6] = [
    "/sign-in",
    "/aanmelden",
    "/api/version",
    "/.well-known/oauth-authorization-server",
    "/.well-known/oauth-protected-resource/mcp",
    "/api/oauth/recommand/client.json",
];

const SITE_PAGES: [&str; 5] = [
    "/",
    "/functies",
    "/juridisch/privacyverklaring",
    "/sitemap.xml",
    "/robots.txt",
];

#[laravel::test]
async fn each_host_answers_its_own_routes_and_no_other(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "hosts_apart", 4, &HOSTS, async |app| {
        for page in SITE_PAGES {
            app.get(format!("{SITE}{page}")).await.assert_ok();
        }
        for page in &SITE_PAGES[1..] {
            app.get(format!("{ADMIN}{page}")).await.assert_not_found();
        }
        for page in APP_PAGES {
            app.get(format!("{APP}{page}")).await.assert_ok();
            app.get(format!("{SITE}{page}")).await.assert_not_found();
        }
        // The dashboard has a sign-in of its own.
        for page in &APP_PAGES[1..] {
            app.get(format!("{ADMIN}{page}")).await.assert_not_found();
        }
        for page in [
            "/functies",
            "/juridisch/privacyverklaring",
            "/sitemap.xml",
            "/robots.txt",
        ] {
            app.get(format!("{APP}{page}")).await.assert_not_found();
        }
        for page in ["/home", "/boekingen", "/invitations/1", "/sign-in/issuer/callback"] {
            app.get(format!("{SITE}{page}")).await.assert_not_found();
        }
        for page in [
            "/oauth/authorize",
            "/.well-known/oauth-protected-resource",
            "/.well-known/oauth-authorization-server",
        ] {
            app.get(format!("{ADMIN}{page}")).await.assert_not_found();
        }
        for endpoint in ["/mcp", "/oauth/token", "/oauth/revoke", "/oauth/authorize"] {
            app.post(format!("{ADMIN}{endpoint}")).await.assert_not_found();
        }
        app.post(format!("{SITE}/mcp")).await.assert_not_found();
        app.post(format!("{SITE}/api/webhooks/ponto")).await.assert_not_found();
        app.post(format!("{APP}/mcp")).await.assert_status(401);
        // A guest on the app's root goes to the sign-in.
        app.get(format!("{APP}/"))
            .await
            .assert_redirect_to(format!("{APP}/sign-in"));
        app.get(format!("{ADMIN}/sign-in"))
            .await
            .assert_ok()
            .assert_inertia()
            .component("Admin/SignIn");
        for host in [SITE, APP, ADMIN] {
            app.get(format!("{host}/up")).await.assert_ok();
        }
        Ok(())
    })
    .await
}

#[laravel::test]
async fn every_host_lets_the_browser_report_to_sentry_in_the_eu(app: Application) -> laravel::Result<()> {
    let enforced = [HOSTS[0], HOSTS[1], HOSTS[2], ("APP_DEBUG", "false")];
    with_own_database(&app, "hosts_csp", 4, &enforced, async |app| {
        for page in [format!("{SITE}/"), format!("{APP}/sign-in"), format!("{ADMIN}/sign-in")] {
            let response = app.get(&page).await;
            let policy = response.header("content-security-policy").expect("a policy");
            let connect = policy
                .split(';')
                .map(str::trim)
                .find(|directive| directive.starts_with("connect-src"))
                .expect("a connect-src");
            assert_eq!(connect, "connect-src 'self' https://*.ingest.de.sentry.io", "{page}");
        }
        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_page_links_to_the_other_host_by_its_url_and_to_its_own_by_path(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "hosts_links", 4, &HOSTS, async |app| {
        app.get(format!("{SITE}/functies"))
            .await
            .assert_inertia()
            .equals("hosts.site", "")
            .equals("hosts.app", APP);
        app.get(format!("{APP}/sign-in"))
            .await
            .assert_inertia()
            .equals("hosts.site", SITE)
            .equals("hosts.app", "");
        Ok(())
    })
    .await
}

#[laravel::test]
async fn one_host_links_by_path(app: Application) {
    app.get("/functies")
        .await
        .assert_inertia()
        .equals("hosts.site", "")
        .equals("hosts.app", "");
}

#[laravel::test]
async fn a_passkey_is_bound_to_the_site_s_host_and_used_on_the_app(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "hosts_passkey", 4, &HOSTS, async |app| {
        app.get(format!("{APP}/sign-in/passkey"))
            .await
            .assert_ok()
            .assert_inertia()
            .equals("options.publicKey.rpId", "opencash.localhost");
        Ok(())
    })
    .await
}

#[laravel::test]
async fn over_https_the_session_cookie_is_the_app_host_s_own(app: Application) -> laravel::Result<()> {
    let hosts = [
        ("SITE_URL", "https://opencash.localhost"),
        ("APP_URL", "https://app.opencash.localhost"),
    ];
    with_own_database(&app, "hosts_cookie", 4, &hosts, async |app| {
        let session = &app.config().session;
        assert!(session.cookie.starts_with("__Host-"), "{}", session.cookie);
        let response = app
            .get("https://app.opencash.localhost/sign-in")
            .header("x-forwarded-proto", "https")
            .await;
        let set_cookie = response
            .headers()
            .get_all("set-cookie")
            .iter()
            .filter_map(|value| value.to_str().ok())
            .find(|value| value.starts_with(&format!("{}=", session.cookie)))
            .expect("the session cookie")
            .to_ascii_lowercase();
        assert!(set_cookie.contains("; secure"), "{set_cookie}");
        assert!(set_cookie.contains("; path=/"), "{set_cookie}");
        assert!(!set_cookie.contains("domain="), "{set_cookie}");
        Ok(())
    })
    .await
}
