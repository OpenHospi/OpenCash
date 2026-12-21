// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! OpenCash as the OAuth 2.1 authorization server of MCP clients (docs/ARCHITECTURE.md 4.15): the
//! metadata, the consent page, the code, the tokens and their revocation.

use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicU32, Ordering};

use app::config::services::OpenBao;
use app::mcp::{Scopes, resource};
use app::models::{AuditAction, AuditRecord, McpGrant, McpToken, TokenKind, User, VerenigingId};
use aws_lc_rs::digest::{SHA256, digest};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::db;
use laravel::http::client::{self, HttpFake};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use url::Url;

use crate::roles::{Cast, as_user};

const CLIENT: &str = "https://client.example.test/oauth/metadata.json";
const REDIRECT: &str = "https://client.example.test/callback";
const LOCAL: &str = "https://local.example.test/oauth/metadata.json";
const LOOPBACK: &str = "http://127.0.0.1/callback";
const VERIFIER: &str = "synthetic-verifier-0123456789-abcdefghijklmnopqrstuvwxyz";
const STATE: &str = "synthetic-state";

fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(digest(&SHA256, verifier.as_bytes()))
}

fn document(id: &str, name: &str, redirects: &[&str]) -> Value {
    json!({
        "client_id": id,
        "client_name": name,
        "redirect_uris": redirects,
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
        "token_endpoint_auth_method": "none",
    })
}

/// Serves the metadata documents of the synthetic clients.
fn clients() -> HttpFake {
    let openbao = laravel::config()
        .section::<OpenBao>()
        .address
        .trim_end_matches('/')
        .to_owned();
    client::fake()
        .allow_stray_requests([format!("{openbao}/*")])
        .with(
            "client.example.test/*",
            document(CLIENT, "Synthetische client", &[REDIRECT]),
        )
        .with("local.example.test/*", document(LOCAL, "Lokale client", &[LOOPBACK]))
        .with(
            "other.example.test/*",
            document("https://elsewhere.example.test/metadata.json", "Verkeerd", &[REDIRECT]),
        )
        .with("down.example.test/*", client::response().status(500))
}

/// The parameters of a valid authorization request, which a test may change or drop.
fn request() -> HashMap<&'static str, String> {
    HashMap::from([
        ("response_type", "code".to_owned()),
        ("client_id", CLIENT.to_owned()),
        ("redirect_uri", REDIRECT.to_owned()),
        ("state", STATE.to_owned()),
        ("code_challenge", challenge(VERIFIER)),
        ("code_challenge_method", "S256".to_owned()),
        ("resource", resource()),
    ])
}

fn authorize(params: &HashMap<&'static str, String>) -> String {
    let mut query = url::form_urlencoded::Serializer::new(String::new());
    for (name, value) in params {
        query.append_pair(name, value);
    }
    format!("/oauth/authorize?{}", query.finish())
}

async fn switch_on(id: VerenigingId) -> laravel::Result<()> {
    id.scope(async || {
        db::query!("UPDATE verenigingen SET mcp_enabled = true WHERE id = {id}")
            .statement()
            .await
            .map(drop)
    })
    .await
}

/// Answers the consent page as an Inertia visit and returns where the browser goes.
async fn answer(
    app: &Application,
    id: VerenigingId,
    user: &User,
    params: &HashMap<&'static str, String>,
    approve: bool,
) -> Url {
    let response = as_user(
        app.post(authorize(params))
            .header("x-inertia", "true")
            .form([("approve", if approve { "1" } else { "0" })]),
        id,
        user,
    )
    .await;
    response.assert_status(409);
    location(&response)
}

fn location(response: &TestResponse) -> Url {
    let header = response
        .header("x-inertia-location")
        .or_else(|| response.header("location"))
        .expect("a location");
    Url::parse(header).expect("a URL")
}

fn param(url: &Url, name: &str) -> Option<String> {
    url.query_pairs()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
}

/// Approves the request as `user` and returns the code.
async fn code(app: &Application, id: VerenigingId, user: &User) -> String {
    let url = answer(app, id, user, &request(), true).await;
    param(&url, "code").expect("a code")
}

/// Returns an address of its own for each call, since the endpoints' allowance per address is
/// shared by the tests running at once.
fn address() -> Ipv4Addr {
    static NEXT: AtomicU32 = AtomicU32::new(0x0a00_0001);
    Ipv4Addr::from(NEXT.fetch_add(1, Ordering::Relaxed))
}

async fn token(app: &Application, form: &[(&str, &str)]) -> TestResponse {
    app.post("/oauth/token").with_ip(address()).form(form.to_vec()).await
}

async fn redeem(app: &Application, code: &str) -> TestResponse {
    token(
        app,
        &[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("code_verifier", VERIFIER),
            ("client_id", CLIENT),
        ],
    )
    .await
}

async fn refresh(app: &Application, refresh_token: &str) -> TestResponse {
    token(
        app,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("client_id", CLIENT),
        ],
    )
    .await
}

fn error_of(response: &TestResponse) -> String {
    response.json()["error"].as_str().unwrap_or_default().to_owned()
}

fn tokens_of(response: &TestResponse) -> (String, String) {
    let body = response.json();
    (
        body["access_token"].as_str().expect("an access token").to_owned(),
        body["refresh_token"].as_str().expect("a refresh token").to_owned(),
    )
}

async fn grants(id: VerenigingId) -> laravel::Result<Vec<McpGrant>> {
    id.scope(async || McpGrant::query().order_by(McpGrant::id).get().await)
        .await
}

async fn tokens(id: VerenigingId) -> laravel::Result<Vec<McpToken>> {
    id.scope(async || McpToken::query().order_by(McpToken::id).get().await)
        .await
}

async fn actions(id: VerenigingId) -> laravel::Result<Vec<AuditAction>> {
    id.scope(async || {
        Ok(AuditRecord::query()
            .order_by(AuditRecord::id)
            .get()
            .await?
            .into_iter()
            .map(|record| record.action)
            .collect())
    })
    .await
}

#[laravel::test]
async fn the_metadata_names_the_endpoints_s256_and_cimd_without_registration(app: Application) {
    let response = app.get("/.well-known/oauth-authorization-server").await;
    response.assert_ok();
    let metadata = response.json();
    let issuer = metadata["issuer"].as_str().expect("an issuer");
    assert!(!issuer.ends_with('/'));
    assert_eq!(metadata["authorization_endpoint"], format!("{issuer}/oauth/authorize"));
    assert_eq!(metadata["token_endpoint"], format!("{issuer}/oauth/token"));
    assert_eq!(metadata["revocation_endpoint"], format!("{issuer}/oauth/revoke"));
    assert_eq!(metadata["code_challenge_methods_supported"], json!(["S256"]));
    assert_eq!(
        metadata["grant_types_supported"],
        json!(["authorization_code", "refresh_token"])
    );
    assert_eq!(metadata["token_endpoint_auth_methods_supported"], json!(["none"]));
    assert_eq!(
        metadata["scopes_supported"],
        json!(["declaraties", "boekhouding:lezen", "boekhouding:schrijven"])
    );
    assert_eq!(metadata["client_id_metadata_document_supported"], true);
    assert_eq!(metadata["authorization_response_iss_parameter_supported"], true);
    assert!(metadata.get("registration_endpoint").is_none());
}

#[test]
fn scopes_read_only_known_names() {
    assert_eq!(
        Scopes::parse("boekhouding:lezen declaraties").map(|scopes| scopes.to_string()),
        Some("declaraties boekhouding:lezen".to_owned())
    );
    for refused in [
        "",
        "admin",
        "declaraties  boekhouding:lezen",
        "declaraties offline_access",
    ] {
        assert_eq!(Scopes::parse(refused), None, "{refused:?} passed");
    }
}

#[laravel::test]
async fn a_guest_is_sent_to_sign_in_first(app: Application) {
    let _http = clients();
    let response = app.get(authorize(&request())).await;
    response.assert_redirect();
    assert!(response.header("location").is_some_and(|to| to.contains("/sign-in")));
}

#[laravel::test]
async fn the_consent_page_names_the_client_its_hosts_the_vereniging_the_scopes(
    app: Application,
) -> laravel::Result<()> {
    let _http = clients();
    let cast = Cast::new(&app, "Synthetica").await?;
    switch_on(cast.id).await?;
    let mut all = request();
    all.insert(
        "scope",
        "declaraties boekhouding:lezen boekhouding:schrijven".to_owned(),
    );

    let page = as_user(app.get(authorize(&all)), cast.id, &cast.pen).await;
    page.assert_ok()
        .assert_inertia()
        .component("Auth/OAuthConsent")
        .equals("problem", Value::Null)
        .equals("vereniging", "Synthetica")
        .equals(
            "client",
            json!({ "name": "Synthetische client", "host": "client.example.test" }),
        )
        .equals("redirectHost", "client.example.test")
        .equals("localOnly", false)
        .equals(
            "scopes",
            json!(["declaraties", "boekhouding:lezen", "boekhouding:schrijven"]),
        );

    // NOTE: owner, 2026-12-20 (#1135, decision 2): each role within its own rights.
    for (user, scopes) in [
        (&cast.aspirant, json!(["declaraties", "boekhouding:lezen"])),
        (&cast.kascommissie, json!(["declaraties", "boekhouding:lezen"])),
        (&cast.bestuurslid, json!(["declaraties", "boekhouding:lezen"])),
        (&cast.lid, json!(["declaraties"])),
    ] {
        as_user(app.get(authorize(&all)), cast.id, user)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("scopes", scopes);
    }
    // Without a scope the client gets the default, still within the role.
    as_user(app.get(authorize(&request())), cast.id, &cast.pen)
        .await
        .assert_inertia()
        .equals("scopes", json!(["declaraties", "boekhouding:lezen"]));

    Ok(())
}

#[laravel::test]
async fn a_member_asking_only_for_the_books_is_refused_on_the_redirect(app: Application) -> laravel::Result<()> {
    let _http = clients();
    let cast = Cast::new(&app, "A").await?;
    switch_on(cast.id).await?;
    let mut params = request();
    params.insert("scope", "boekhouding:lezen".to_owned());

    let url = location(&as_user(app.get(authorize(&params)), cast.id, &cast.lid).await);
    assert_eq!(param(&url, "error").as_deref(), Some("invalid_scope"));

    Ok(())
}

#[laravel::test]
async fn a_client_with_only_loopback_redirects_gets_a_warning(app: Application) -> laravel::Result<()> {
    let _http = clients();
    let cast = Cast::new(&app, "A").await?;
    switch_on(cast.id).await?;
    let mut params = request();
    params.insert("client_id", LOCAL.to_owned());
    // NOTE: draft-ietf-oauth-v2-1-18 8.4.2: the port of a loopback IP literal varies.
    params.insert("redirect_uri", "http://127.0.0.1:51004/callback".to_owned());

    as_user(app.get(authorize(&params)), cast.id, &cast.pen)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("localOnly", true)
        .equals("redirectHost", "127.0.0.1");
    let url = answer(&app, cast.id, &cast.pen, &params, true).await;
    assert_eq!(url.port(), Some(51004));
    assert!(param(&url, "code").is_some());

    Ok(())
}

#[laravel::test]
async fn with_the_switch_off_the_page_says_so_and_grants_nothing(app: Application) -> laravel::Result<()> {
    let http = clients();
    let cast = Cast::new(&app, "A").await?;

    as_user(app.get(authorize(&request())), cast.id, &cast.pen)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("problem", "off")
        .equals("vereniging", "A")
        .missing("client");
    as_user(
        app.post(authorize(&request()))
            .header("x-inertia", "true")
            .form([("approve", "1")]),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_ok()
    .assert_inertia()
    .equals("problem", "off");
    http.assert_not_sent(|request| request.url().contains("example.test"));
    assert!(grants(cast.id).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_request_without_a_valid_client_or_redirect_is_never_sent_back(app: Application) -> laravel::Result<()> {
    let _http = clients();
    let cast = Cast::new(&app, "A").await?;
    switch_on(cast.id).await?;

    // NOTE: draft-ietf-oauth-v2-1-13 4.1.2.1; CIMD-03 6.1: such an error is shown, never redirected.
    let cases: [(&str, Option<&str>, u16, &str); 7] = [
        ("client_id", None, 400, "client"),
        (
            "client_id",
            Some("http://client.example.test/oauth/metadata.json"),
            400,
            "client",
        ),
        ("client_id", Some("https://10.0.0.1/oauth/metadata.json"), 400, "client"),
        (
            "client_id",
            Some("https://other.example.test/metadata.json"),
            400,
            "client",
        ),
        (
            "client_id",
            Some("https://down.example.test/metadata.json"),
            503,
            "unreachable",
        ),
        (
            "redirect_uri",
            Some("https://evil.example.test/callback"),
            400,
            "redirect",
        ),
        (
            "redirect_uri",
            Some("https://client.example.test/callback/"),
            400,
            "redirect",
        ),
    ];
    for (name, value, status, problem) in cases {
        let mut params = request();
        match value {
            Some(value) => params.insert(name, value.to_owned()),
            None => params.remove(name),
        };
        let page = as_user(app.get(authorize(&params)), cast.id, &cast.pen).await;
        page.assert_status(status)
            .assert_header_missing("location")
            .assert_inertia()
            .equals("problem", problem);
    }

    Ok(())
}

#[laravel::test]
async fn a_bad_request_is_refused_on_the_redirect_with_state_and_iss(app: Application) -> laravel::Result<()> {
    let _http = clients();
    let cast = Cast::new(&app, "A").await?;
    switch_on(cast.id).await?;

    let cases: [(&str, Option<&str>, &str); 9] = [
        // NOTE: ASVS 5.0 10.4.6: a challenge is required and `plain` is refused.
        ("code_challenge_method", Some("plain"), "invalid_request"),
        ("code_challenge_method", None, "invalid_request"),
        ("code_challenge", None, "invalid_request"),
        ("code_challenge", Some("short"), "invalid_request"),
        // NOTE: RFC 8707 section 2: only the MCP server is a resource.
        ("resource", Some("https://elsewhere.example.test/mcp"), "invalid_target"),
        ("resource", None, "invalid_target"),
        ("scope", Some("declaraties admin"), "invalid_scope"),
        ("response_type", Some("token"), "unsupported_response_type"),
        ("response_mode", Some("fragment"), "invalid_request"),
    ];
    for (name, value, error) in cases {
        let mut params = request();
        match value {
            Some(value) => params.insert(name, value.to_owned()),
            None => params.remove(name),
        };
        let url = location(&as_user(app.get(authorize(&params)), cast.id, &cast.pen).await);
        assert_eq!(url.host_str(), Some("client.example.test"), "{name}");
        assert_eq!(param(&url, "error").as_deref(), Some(error), "{name}");
        assert_eq!(param(&url, "state").as_deref(), Some(STATE));
        assert_eq!(param(&url, "iss"), Some(app::mcp::issuer()));
        assert_eq!(param(&url, "code"), None);
    }
    assert!(grants(cast.id).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_denial_goes_back_as_access_denied_and_grants_nothing(app: Application) -> laravel::Result<()> {
    let _http = clients();
    let cast = Cast::new(&app, "A").await?;
    switch_on(cast.id).await?;

    let url = answer(&app, cast.id, &cast.pen, &request(), false).await;
    assert_eq!(param(&url, "error").as_deref(), Some("access_denied"));
    assert_eq!(param(&url, "state").as_deref(), Some(STATE));
    assert_eq!(param(&url, "iss"), Some(app::mcp::issuer()));
    assert!(grants(cast.id).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn an_approval_sends_a_code_that_buys_tokens_once(app: Application) -> laravel::Result<()> {
    let _http = clients();
    let cast = Cast::new(&app, "A").await?;
    switch_on(cast.id).await?;

    let url = answer(&app, cast.id, &cast.pen, &request(), true).await;
    assert_eq!(url.as_str().split('?').next(), Some(REDIRECT));
    assert_eq!(param(&url, "state").as_deref(), Some(STATE));
    assert_eq!(param(&url, "iss"), Some(app::mcp::issuer()));
    let code = param(&url, "code").expect("a code");

    let issued = redeem(&app, &code).await;
    issued
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json_path("token_type", "Bearer")
        .assert_json_path("expires_in", 600)
        .assert_json_path("scope", "declaraties boekhouding:lezen");
    let (access, refresh_token) = tokens_of(&issued);
    assert_ne!(access, refresh_token);
    assert_eq!(URL_SAFE_NO_PAD.decode(&access).map(|bytes| bytes.len()).ok(), Some(32));

    let grant = grants(cast.id).await?.remove(0);
    assert_eq!(grant.user_id, cast.pen.id);
    assert_eq!(grant.vereniging_id, cast.id);
    assert_eq!(grant.resource, resource());
    assert!(grant.connected_at.is_some());
    // Codes and tokens are stored as their SHA-256 only.
    let stored = tokens(cast.id).await?;
    assert_eq!(stored.len(), 2);
    assert_eq!(stored[0].token_hash, digest(&SHA256, access.as_bytes()).as_ref());

    // NOTE: ASVS 5.0 10.4.2: a second use is refused and revokes what the code bought.
    let again = redeem(&app, &code).await;
    again.assert_status(400);
    assert_eq!(error_of(&again), "invalid_grant");
    assert!(grants(cast.id).await?[0].revoked_at.is_some());
    assert!(tokens(cast.id).await?.iter().all(|token| token.revoked_at.is_some()));
    refresh(&app, &refresh_token).await.assert_status(400);
    let actions = actions(cast.id).await?;
    assert!(actions.contains(&AuditAction::McpGrantApproved));
    assert!(actions.contains(&AuditAction::McpCodeReplayed));

    Ok(())
}

#[laravel::test]
async fn a_code_is_bound_to_its_client_verifier_resource_and_minute(app: Application) -> laravel::Result<()> {
    let _http = clients();
    let cast = Cast::new(&app, "A").await?;
    switch_on(cast.id).await?;
    let other_verifier = "another-synthetic-verifier-0123456789-abcdefghijklmn";

    let cases: [(&str, &str, &str); 5] = [
        (
            "client_id",
            "https://local.example.test/oauth/metadata.json",
            "invalid_grant",
        ),
        ("code_verifier", other_verifier, "invalid_grant"),
        ("code_verifier", "too-short", "invalid_grant"),
        ("redirect_uri", "https://client.example.test/elsewhere", "invalid_grant"),
        ("resource", "https://elsewhere.example.test/mcp", "invalid_target"),
    ];
    for (name, value, error) in cases {
        let code = code(&app, cast.id, &cast.pen).await;
        let mut form = vec![
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("code_verifier", VERIFIER),
            ("client_id", CLIENT),
        ];
        form.retain(|(key, _)| *key != name);
        form.push((name, value));
        let refused = token(&app, &form).await;
        refused.assert_status(400);
        assert_eq!(error_of(&refused), error, "{name}");
        // The refused attempt used the code up.
        assert_eq!(error_of(&redeem(&app, &code).await), "invalid_grant");
    }

    // NOTE: ASVS 5.0 10.4.3: the code lives 60 seconds.
    let late = code(&app, cast.id, &cast.pen).await;
    app.travel(61.seconds());
    assert_eq!(error_of(&redeem(&app, &late).await), "invalid_grant");
    app.travel_back();
    let on_time = code(&app, cast.id, &cast.pen).await;
    app.travel(59.seconds());
    redeem(&app, &on_time).await.assert_ok();
    app.travel_back();

    assert_eq!(error_of(&redeem(&app, "SyntheticUnknownCode").await), "invalid_grant");
    assert!(tokens(cast.id).await?.len() == 2);

    Ok(())
}

#[laravel::test]
async fn the_switch_turned_off_before_the_exchange_refuses_it(app: Application) -> laravel::Result<()> {
    let _http = clients();
    let cast = Cast::new(&app, "A").await?;
    switch_on(cast.id).await?;
    let code = code(&app, cast.id, &cast.pen).await;
    let id = cast.id;
    id.scope(async || {
        db::query!("UPDATE verenigingen SET mcp_enabled = false WHERE id = {id}")
            .statement()
            .await
            .map(drop)
    })
    .await?;

    assert_eq!(error_of(&redeem(&app, &code).await), "invalid_grant");
    assert!(tokens(cast.id).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_refresh_token_rotates_and_a_replay_ends_the_grant(app: Application) -> laravel::Result<()> {
    let _http = clients();
    let cast = Cast::new(&app, "A").await?;
    switch_on(cast.id).await?;
    let (_, first) = tokens_of(&redeem(&app, &code(&app, cast.id, &cast.pen).await).await);

    let rotated = refresh(&app, &first).await;
    rotated.assert_ok().assert_header("cache-control", "no-store");
    let (_, second) = tokens_of(&rotated);
    assert_ne!(first, second);

    // NOTE: draft-ietf-oauth-v2-1-13 4.3.1: the replay of a rotated token revokes the grant.
    assert_eq!(error_of(&refresh(&app, &first).await), "invalid_grant");
    assert_eq!(error_of(&refresh(&app, &second).await), "invalid_grant");
    assert!(grants(cast.id).await?[0].revoked_at.is_some());
    assert!(actions(cast.id).await?.contains(&AuditAction::McpRefreshTokenReplayed));

    Ok(())
}

// NOTE: RFC 6749 5.2 (`invalid_grant`: a refresh token "issued to another client") and RFC 9700
// 4.14.2: the token is judged only within its own client, so a rotated token sent with another
// client_id is refused like an unknown one. The replay that ends the grant is the client's own.
#[laravel::test]
async fn a_replay_under_another_client_is_refused_and_leaves_the_grant(app: Application) -> laravel::Result<()> {
    let _http = clients();
    let cast = Cast::new(&app, "A").await?;
    switch_on(cast.id).await?;
    let (_, first) = tokens_of(&redeem(&app, &code(&app, cast.id, &cast.pen).await).await);
    let rotated = refresh(&app, &first).await;
    rotated.assert_ok();
    let (_, second) = tokens_of(&rotated);

    let replayed = token(
        &app,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", &first),
            ("client_id", LOCAL),
        ],
    )
    .await;

    assert_eq!(error_of(&replayed), "invalid_grant");
    assert!(grants(cast.id).await?[0].revoked_at.is_none());
    assert!(!actions(cast.id).await?.contains(&AuditAction::McpRefreshTokenReplayed));
    refresh(&app, &second).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn a_refresh_is_refused_to_another_client_an_access_token_and_wider_scopes(
    app: Application,
) -> laravel::Result<()> {
    let _http = clients();
    let cast = Cast::new(&app, "A").await?;
    switch_on(cast.id).await?;
    let (access, refresh_token) = tokens_of(&redeem(&app, &code(&app, cast.id, &cast.pen).await).await);

    let other = token(
        &app,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", &refresh_token),
            ("client_id", LOCAL),
        ],
    )
    .await;
    assert_eq!(error_of(&other), "invalid_grant");
    assert_eq!(error_of(&refresh(&app, &access).await), "invalid_grant");
    let wider = token(
        &app,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", &refresh_token),
            ("client_id", CLIENT),
            ("scope", "declaraties boekhouding:schrijven"),
        ],
    )
    .await;
    assert_eq!(error_of(&wider), "invalid_scope");
    let narrower = token(
        &app,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", &refresh_token),
            ("client_id", CLIENT),
            ("scope", "declaraties"),
        ],
    )
    .await;
    narrower.assert_ok().assert_json_path("scope", "declaraties");
    for (form, error) in [
        (vec![("grant_type", "password")], "unsupported_grant_type"),
        (vec![("client_id", CLIENT)], "invalid_request"),
        (
            vec![("grant_type", "refresh_token"), ("client_id", CLIENT)],
            "invalid_request",
        ),
        (
            vec![("grant_type", "authorization_code"), ("code", "x")],
            "invalid_request",
        ),
    ] {
        assert_eq!(error_of(&token(&app, &form).await), error);
    }

    Ok(())
}

#[laravel::test]
async fn a_refresh_token_ends_after_14_idle_days_and_the_grant_after_90(app: Application) -> laravel::Result<()> {
    let _http = clients();
    let cast = Cast::new(&app, "A").await?;
    switch_on(cast.id).await?;

    // NOTE: owner, 2026-12-20 (#1135, decision 5); ASVS 5.0 10.4.8.
    let (_, idle) = tokens_of(&redeem(&app, &code(&app, cast.id, &cast.pen).await).await);
    app.travel((14 * 86_400 + 1).seconds());
    assert_eq!(error_of(&refresh(&app, &idle).await), "invalid_grant");
    app.travel_back();

    let (_, mut current) = tokens_of(&redeem(&app, &code(&app, cast.id, &cast.pen).await).await);
    for _ in 0..6 {
        app.travel((13 * 86_400).seconds());
        let rotated = refresh(&app, &current).await;
        rotated.assert_ok();
        current = tokens_of(&rotated).1;
    }
    // 78 days in: the next refresh token lasts only until day 90.
    app.travel((12 * 86_400 + 1).seconds());
    assert_eq!(error_of(&refresh(&app, &current).await), "invalid_grant");

    Ok(())
}

#[laravel::test]
async fn revocation_ends_an_access_token_or_the_whole_grant(app: Application) -> laravel::Result<()> {
    let _http = clients();
    let cast = Cast::new(&app, "A").await?;
    switch_on(cast.id).await?;
    let (access, refresh_token) = tokens_of(&redeem(&app, &code(&app, cast.id, &cast.pen).await).await);
    let revoke = async |form: Vec<(&str, &str)>| app.post("/oauth/revoke").with_ip(address()).form(form).await;

    // NOTE: RFC 7009 2.1: only the client the token was issued to revokes it.
    let other = revoke(vec![("token", &access), ("client_id", LOCAL)]).await;
    other.assert_status(400);
    assert_eq!(error_of(&other), "invalid_client");
    assert_eq!(error_of(&revoke(vec![("token", &access)]).await), "invalid_request");
    // NOTE: RFC 7009 2.2: an unknown token is no error.
    revoke(vec![("token", "SyntheticUnknownToken"), ("client_id", CLIENT)])
        .await
        .assert_ok();

    revoke(vec![("token", &access), ("client_id", CLIENT)])
        .await
        .assert_ok();
    let stored = tokens(cast.id).await?;
    let access_row = stored
        .iter()
        .find(|token| token.kind == TokenKind::Access)
        .expect("the access token");
    assert!(access_row.revoked_at.is_some());
    assert!(grants(cast.id).await?[0].revoked_at.is_none());

    revoke(vec![("token", &refresh_token), ("client_id", CLIENT)])
        .await
        .assert_ok();
    assert!(grants(cast.id).await?[0].revoked_at.is_some());
    assert_eq!(error_of(&refresh(&app, &refresh_token).await), "invalid_grant");
    let actions = actions(cast.id).await?;
    assert!(actions.contains(&AuditAction::McpAccessTokenRevoked));
    assert!(actions.contains(&AuditAction::McpGrantRevoked));

    Ok(())
}

#[laravel::test]
async fn a_grant_belongs_to_the_vereniging_of_the_session_alone(app: Application) -> laravel::Result<()> {
    let _http = clients();
    let a = Cast::new(&app, "A").await?;
    let b = Cast::new(&app, "B").await?;
    switch_on(a.id).await?;

    // B has the switch off, whatever A does.
    as_user(app.get(authorize(&request())), b.id, &b.pen)
        .await
        .assert_inertia()
        .equals("problem", "off");
    switch_on(b.id).await?;
    as_user(app.get(authorize(&request())), b.id, &b.pen)
        .await
        .assert_inertia()
        .equals("vereniging", "B");

    let (_, refresh_a) = tokens_of(&redeem(&app, &code(&app, a.id, &a.pen).await).await);
    tokens_of(&redeem(&app, &code(&app, b.id, &b.lid).await).await);
    let in_a = grants(a.id).await?;
    let in_b = grants(b.id).await?;
    assert_eq!(in_a.len(), 1);
    assert_eq!(in_b.len(), 1);
    assert_eq!(in_a[0].user_id, a.pen.id);
    assert_eq!(in_b[0].user_id, b.lid.id);
    assert_eq!(in_b[0].scopes, "declaraties");
    assert!(tokens(b.id).await?.iter().all(|token| token.vereniging_id == b.id));

    // B switching off ends nothing of A.
    let id = b.id;
    id.scope(async || {
        db::query!("UPDATE verenigingen SET mcp_enabled = false WHERE id = {id}")
            .statement()
            .await
            .map(drop)
    })
    .await?;
    refresh(&app, &refresh_a).await.assert_ok();

    Ok(())
}
