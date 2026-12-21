// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The provider a penningmeester picks under Inloggen (#1261): Congressus, Microsoft Entra ID,
//! Google Workspace or another issuer, each checked against its discovery document, and the test
//! sign-in that confirms an issuer before members see it.

use app::models::{GOOGLE, MICROSOFT};

use super::link::founder;
use super::*;

const TENANT: &str = "00000000-0000-4000-8000-0000000000aa";
const ENTRA_DISCOVERY: &str =
    "login.microsoftonline.com/00000000-0000-4000-8000-0000000000aa/v2.0/.well-known/openid-configuration";

/// A discovery document for `issuer` with its endpoints on the same host, and the scopes given.
fn document(issuer: &str, scopes: &[&str]) -> Value {
    json!({
        "issuer": issuer,
        "authorization_endpoint": format!("{issuer}/authorize"),
        "token_endpoint": format!("{issuer}/token"),
        "userinfo_endpoint": format!("{issuer}/userinfo"),
        "jwks_uri": format!("{issuer}/keys"),
        "response_types_supported": ["code"],
        "code_challenge_methods_supported": ["S256"],
        "id_token_signing_alg_values_supported": ["RS256"],
        "scopes_supported": scopes,
    })
}

/// Connects as `provider` with `address`; returns the response.
async fn save(app: &Application, vereniging: VerenigingId, pen: &User, provider: &str, address: &str) -> TestResponse {
    as_user(
        app.put(format!("{SETTINGS}/issuer")).form([
            ("provider", provider),
            ("address", address),
            ("client_id", CLIENT_ID),
            ("client_secret", SECRET),
        ]),
        vereniging,
        pen,
    )
    .await
}

async fn issuer(vereniging: VerenigingId) -> laravel::Result<Option<Issuer>> {
    vereniging.scope(async || Issuer::of(vereniging).await).await
}

// NOTE: Microsoft identity platform, OpenID Connect metadata: one tenant's issuer is
// `https://login.microsoftonline.com/<tenant>/v2.0`; `common` and its kin name no single tenant.
#[laravel::test]
async fn microsoft_takes_the_tenant_and_refuses_a_shared_endpoint(app: Application) -> laravel::Result<()> {
    let entra = format!("{MICROSOFT}{TENANT}/v2.0");
    let http = fake().with(
        ENTRA_DISCOVERY,
        document(&entra, &["openid", "profile", "email", "offline_access"]),
    );
    let (a, pen) = vereniging(&app, "A").await?;

    for shared in ["common", "organizations", "consumers", "https://evil.example.test/x"] {
        save(&app, a, &pen, "microsoft", shared)
            .await
            .assert_redirect_back_with_errors(&["address"]);
    }
    assert!(issuer(a).await?.is_none());
    http.assert_not_sent(|request| request.url().contains("common"));

    save(&app, a, &pen, "microsoft", TENANT)
        .await
        .assert_redirect_to(SETTINGS);
    let saved = issuer(a).await?.expect("the issuer");
    assert_eq!(saved.issuer, entra);
    assert_eq!(saved.kind, IssuerKind::Generic);
    assert_eq!(saved.provider(), "microsoft");
    assert!(saved.confirmed_at.is_none(), "a new issuer waits for its test");

    Ok(())
}

#[laravel::test]
async fn google_takes_no_address(app: Application) -> laravel::Result<()> {
    let _http = fake().with(
        "accounts.google.com/.well-known/openid-configuration",
        document(GOOGLE, &["openid", "email", "profile"]),
    );
    let (a, pen) = vereniging(&app, "A").await?;

    save(&app, a, &pen, "google", "https://elders.example.test")
        .await
        .assert_redirect_to(SETTINGS);
    let saved = issuer(a).await?.expect("the issuer");
    assert_eq!(saved.issuer, GOOGLE);
    assert_eq!(saved.provider(), "google");

    Ok(())
}

// NOTE: Google, "OpenID Connect", "Authentication URI parameters" and "Refresh tokens": a refresh
// token only for `access_type=offline` and only at the first code exchange. Only an MCP grant needs
// one, so an ordinary sign-in shows no consent screen (#1357).
#[laravel::test]
async fn an_ordinary_google_sign_in_asks_no_refresh_token(app: Application) -> laravel::Result<()> {
    let _http = fake().with(
        "accounts.google.com/.well-known/openid-configuration",
        document(GOOGLE, &["openid", "email", "profile"]),
    );
    let (a, pen) = vereniging(&app, "A").await?;
    save(&app, a, &pen, "google", "https://elders.example.test")
        .await
        .assert_redirect_to(SETTINGS);
    let (_, link) = invite(&app, a, "lid@example.test").await?;

    let start = accept_through_issuer(&app, &link).await;
    let location = url::Url::parse(start.header("location").expect("a redirect")).expect("a URL");
    assert!(location.as_str().starts_with(&format!("{GOOGLE}/authorize?")));
    let query: HashMap<_, _> = location.query_pairs().into_owned().collect();
    assert!(!query.contains_key("access_type"));
    assert!(!query.contains_key("prompt"));
    assert_eq!(query["scope"], "openid email profile");

    Ok(())
}

/// Signs a member in through the fake issuer, then makes the vereniging's issuer Google; returns the
/// member's session.
async fn google_member(app: &Application) -> laravel::Result<TestResponse> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(app, "A").await?;
    connect(app, a, &pen).await;
    let session = join(app, &idp, a, "1234", "lid@example.test").await;
    session.assert_redirect_to("/home");
    a.scope(async || {
        let mut issuer = Issuer::of(a).await?.expect("the issuer");
        update!(issuer {
            kind: IssuerKind::Generic,
            issuer: GOOGLE.to_owned(),
            authorization_endpoint: format!("{GOOGLE}/authorize"),
        })
        .await
        .map(drop)
    })
    .await?;

    Ok(session)
}

/// Asks a re-authentication with `body` and returns the query of the request sent to Google.
async fn reauthentication(app: &Application, session: &TestResponse, body: Value) -> HashMap<String, String> {
    let start = app
        .post("/account/passkeys/issuer")
        .with_cookies_from(session)
        .json(body)
        .await;
    let location = url::Url::parse(start.header("location").expect("a redirect")).expect("a URL");
    assert!(location.as_str().starts_with(&format!("{GOOGLE}/authorize?")));
    location.query_pairs().into_owned().collect()
}

// NOTE: Google, "OpenID Connect", "Refresh tokens", and OIDC Core 1.0 section 3.1.2.1: the fresh
// sign-in an MCP consent asks gets the refresh token that keeps the grant past the session (#1357).
#[laravel::test]
async fn google_is_asked_for_a_refresh_token_only_for_an_mcp_consent(app: Application) -> laravel::Result<()> {
    let session = google_member(&app).await?;

    let mcp = reauthentication(&app, &session, json!({ "back": "toestemming" })).await;
    assert_eq!(mcp["access_type"], "offline");
    assert_eq!(mcp["prompt"], "login consent");
    assert_eq!(mcp["max_age"], "0");

    let other = reauthentication(&app, &session, json!({ "back": "profiel" })).await;
    assert!(!other.contains_key("access_type"));
    assert_eq!(other["prompt"], "login");

    Ok(())
}

// NOTE: Congressus kennisbank 2637210: only a Congressus website offers the `bank` scope, so a
// website saved under the wrong provider is refused before anyone signs in through it.
#[laravel::test]
async fn a_provider_that_does_not_match_the_website_is_refused(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let idp = Idp::new();
        let _http = idp.fake(discovery());
        save(&app, a, &pen, "generic", "leden.example.test")
            .await
            .assert_redirect_back_with_errors(&["address"]);
    }
    {
        let idp = Idp::new();
        let mut plain = discovery();
        plain["scopes_supported"] = json!(["openid", "profile", "email"]);
        let _http = idp.fake(plain);
        save(&app, a, &pen, "congressus", "leden.example.test")
            .await
            .assert_redirect_back_with_errors(&["address"]);
        assert!(issuer(a).await?.is_none());
        save(&app, a, &pen, "generic", "leden.example.test")
            .await
            .assert_redirect_to(SETTINGS);
    }
    save(&app, a, &pen, "generic", "")
        .await
        .assert_redirect_back_with_errors(&["address"]);

    Ok(())
}

// NOTE: owner, 2026-12-20 (#1261): a new issuer is not listed and its domains do not route until one
// sign-in through it worked; an invitation through it still works and confirms it.
#[laravel::test]
async fn an_untested_issuer_is_not_listed_until_a_sign_in_through_it_works(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect_untested(&app, a, &pen).await;

    let listed = app.get("/sign-in/verenigingen").await.json();
    assert!(
        listed
            .as_array()
            .expect("a list")
            .iter()
            .all(|vereniging| vereniging["id"] != json!(i64::from(a)))
    );
    pick(&app, a).await.assert_status(422);

    join(&app, &idp, a, "5", "vijf@example.test")
        .await
        .assert_redirect_to("/home");
    assert!(issuer(a).await?.expect("the issuer").confirmed_at.is_some());
    let listed = app.get("/sign-in/verenigingen").await.json();
    assert!(
        listed
            .as_array()
            .expect("a list")
            .iter()
            .any(|vereniging| vereniging["id"] == json!(i64::from(a)))
    );

    Ok(())
}

#[laravel::test]
async fn a_domain_routes_only_to_a_tested_issuer(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let dns = Arc::new(domains::FakeDns::default());
    app.swap_as(Arc::clone(&dns) as Arc<dyn Dns>);
    let (a, pen) = vereniging(&app, "A").await?;
    connect_untested(&app, a, &pen).await;
    make_generic(a).await?;
    let domain = a
        .scope(async || SignInDomain::add(&pen, "vereniging.example.test").await)
        .await?;
    dns.set(&domain.record_name(), &domain.record_value());
    as_user(app.put(format!("{SETTINGS}/domains/{}", domain.id)), a, &pen)
        .await
        .assert_redirect_to(SETTINGS);
    let routed = || app.post("/sign-in").form([("email", "wie@vereniging.example.test")]);

    routed().await.assert_redirect_to("/sign-in/methods");
    a.scope(async || {
        let mut issuer = Issuer::of(a).await?.expect("the issuer");
        update!(issuer {
            confirmed_at: Some(laravel::now().timestamp()),
        })
        .await
        .map(drop)
    })
    .await?;
    authorization(&routed().await);

    Ok(())
}

// NOTE: ASVS 5.0 7.5.1: the test links the penningmeester's own account only after a fresh passkey
// sign-in, and the answer comes back to the settings, where the issuer now works.
#[laravel::test]
async fn the_penningmeester_s_test_links_the_own_account_and_confirms_the_issuer(
    app: Application,
) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen, session, mut passkey) = founder(&app, "A").await?;
    a.scope(async || {
        let mut issuer = Issuer::of(a).await?.expect("the issuer");
        update!(issuer { confirmed_at: None }).await.map(drop)
    })
    .await?;

    // Without the fresh sign-in nothing is sent to the issuer.
    let page = app.get(SETTINGS).with_cookies_from(&session).await;
    app.post(format!("{SETTINGS}/test"))
        .with_cookies_from(&page)
        .json(json!({}))
        .await
        .assert_status(422);

    let page = app.get(SETTINGS).with_cookies_from(&session).await;
    assert_eq!(page.assert_inertia().prop("linked"), Some(&json!(false)));
    let confirm = page.assert_inertia().prop("test").cloned().expect("the challenge");
    passkey.counter += 1;
    let start = app
        .post(format!("{SETTINGS}/test"))
        .with_cookies_from(&page)
        .json(json!({ "confirmation": passkey.get(&confirm, UP | UV) }))
        .await;
    let request = authorization(&start);
    idp.answer(idp.sign(&claims("9", &request["nonce"])), info("9", "pen@example.test"));
    let back = callback(&app, &start, &format!("code=c9&state={}", request["state"])).await;
    back.assert_redirect_to(SETTINGS);

    let issuer = issuer(a).await?.expect("the issuer");
    assert!(issuer.confirmed_at.is_some());
    assert_eq!(issuer.vouches_email, Some(false));
    let pen = a.scope(async || User::find_or_fail(pen.id).await).await?;
    assert!(pen.issuer_subject_index.is_some());

    // Linked, the test signs in at the issuer again.
    let again = app
        .post(format!("{SETTINGS}/test"))
        .with_cookies_from(&back)
        .json(json!({}))
        .await;
    assert_eq!(authorization(&again)["prompt"], "login");

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_tests_the_issuer(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let cast = Cast::new(&app, "A").await?;
    connect(&app, cast.id, &cast.pen).await;

    as_user(
        app.post(format!("{SETTINGS}/test")).json(json!({})),
        cast.id,
        &cast.bestuurslid,
    )
    .await
    .assert_forbidden();

    Ok(())
}

// NOTE: OIDC Discovery 1.0 section 3: a generic issuer that lists no `offline_access` is not asked
// for a refresh token, so the settings never warn about one.
#[laravel::test]
async fn an_issuer_without_offline_access_never_warns_about_refresh_tokens(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let mut plain = discovery();
    plain["scopes_supported"] = json!(["openid", "profile", "email"]);
    let _http = idp.fake(plain);
    let (a, pen) = vereniging(&app, "A").await?;
    save(&app, a, &pen, "generic", "leden.example.test")
        .await
        .assert_redirect_to(SETTINGS);

    let (_, link) = invite(&app, a, "zes@example.test").await?;
    let start = accept_through_issuer(&app, &link).await;
    let request = authorization(&start);
    idp.answer(idp.sign(&claims("6", &request["nonce"])), info("6", "zes@example.test"));
    idp.withhold_refresh_token();
    callback(&app, &start, &format!("code=c6&state={}", request["state"]))
        .await
        .assert_redirect_to("/home");

    let issuer = issuer(a).await?.expect("the issuer");
    assert_eq!(issuer.refresh_tokens, None);
    assert!(issuer.confirmed_at.is_some());

    Ok(())
}
