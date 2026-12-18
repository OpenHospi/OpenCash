// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Sign-in through a vereniging's own OIDC issuer, against an issuer the HTTP fake plays: discovery,
//! the code flow with PKCE, the ID token checks, the account by issuer and `sub`, the one-factor
//! scope, the settings and the routing of a proven domain.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use app::config::services::OpenBao;
use app::models::{
    AuditAction, AuditRecord, DEVICE_COOKIE, Dns, Grant, Issuer, IssuerKind, Passkey, Role, SignInDomain,
    UnknownDeviceNotice, User, Vereniging, VerenigingId,
};
use aws_lc_rs::rand::SystemRandom;
// pq-exempt: a test issuer signs with RS256, the algorithm OIDC Core 1.0 section 15.1 requires and Congressus offers (ARCHITECTURE 4.4, #80).
use aws_lc_rs::rsa::KeySize;
// pq-exempt: as above.
use aws_lc_rs::signature::{KeyPair, RSA_PKCS1_SHA256, RsaKeyPair};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::http::client::{self, Request};
use laravel::model::update;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::roles::{Cast, as_user};
use crate::sign_in::{Authenticator, UP, UV, app_url};
use crate::verenigingen::{give_role, vereniging};

pub(crate) const ISSUER: &str = "https://leden.example.test";
pub(crate) const CLIENT_ID: &str = "opencash-app";
pub(crate) const SECRET: &str = "synthetic-secret-1";
const SETTINGS: &str = "/settings/sign-in";

fn openbao() -> String {
    laravel::config()
        .section::<OpenBao>()
        .address
        .trim_end_matches('/')
        .to_owned()
}

/// Fakes every outgoing request but the key service's, which the tests run for real.
fn fake() -> client::HttpFake {
    client::fake().allow_stray_requests([format!("{}/*", openbao())])
}

fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// An issuer with one RSA key, whose token endpoint answers with the body a test sets, and a
/// refresh with the status and body a test sets.
pub(crate) struct Idp {
    // pq-exempt: a test issuer signs with RS256 (ARCHITECTURE 4.4, #80).
    key: RsaKeyPair,
    token: Arc<Mutex<Value>>,
    userinfo: Arc<Mutex<Value>>,
    refresh: Arc<Mutex<(u16, Value)>>,
}

impl Idp {
    pub(crate) fn new() -> Self {
        Self {
            key: RsaKeyPair::generate(KeySize::Rsa2048).expect("an RSA key"),
            token: Arc::new(Mutex::new(Value::Null)),
            userinfo: Arc::new(Mutex::new(Value::Null)),
            refresh: Arc::new(Mutex::new((
                200,
                json!({ "access_token": "synthetic-access-2", "token_type": "bearer", "expires_in": 240 }),
            ))),
        }
    }

    /// Answers the next refreshes with `status` and `body` (RFC 6749 sections 5.1 and 5.2).
    pub(crate) fn answer_refresh(&self, status: u16, body: Value) {
        *self.refresh.lock().expect("the refresh") = (status, body);
    }

    fn jwks(&self) -> Value {
        let (n, e) = components(self.key.public_key().as_ref());
        json!({ "keys": [{
            "kty": "RSA", "alg": "RS256", "use": "sig", "kid": "k1",
            "n": b64(n), "e": b64(e),
        }]})
    }

    /// Signs `claims` with `alg` in the header.
    fn sign_as(&self, alg: &str, claims: &Value) -> String {
        let header = b64(json!({ "alg": alg, "kid": "k1", "typ": "JWT" }).to_string().as_bytes());
        let payload = b64(claims.to_string().as_bytes());
        let message = format!("{header}.{payload}");
        let mut signature = vec![0; self.key.public_modulus_len()];
        self.key
            .sign(
                &RSA_PKCS1_SHA256,
                &SystemRandom::new(),
                message.as_bytes(),
                &mut signature,
            )
            .expect("a signature");

        format!("{message}.{}", b64(&signature))
    }

    pub(crate) fn sign(&self, claims: &Value) -> String {
        self.sign_as("RS256", claims)
    }

    /// Fakes the issuer's endpoints; `discovery` answers at the issuer's well-known URL.
    pub(crate) fn fake(&self, discovery: Value) -> client::HttpFake {
        let jwks = self.jwks();
        let token = Arc::clone(&self.token);
        let userinfo = Arc::clone(&self.userinfo);
        let refresh = Arc::clone(&self.refresh);
        fake()
            .with("leden.example.test/.well-known/openid-configuration", discovery)
            .with("leden.example.test/.well-known/jwks.json", jwks)
            .with("leden.example.test/oauth/token", move |request: &Request| {
                if request.data()["grant_type"] == "refresh_token" {
                    let (status, body) = refresh.lock().expect("the refresh").clone();
                    client::response().status(status).json(body)
                } else {
                    client::response().json(token.lock().expect("the token").clone())
                }
            })
            .with("leden.example.test/oauth/userinfo", move |_: &Request| {
                userinfo.lock().expect("the userinfo").clone()
            })
    }

    /// Answers the next exchange with an ID token of `claims` and the userinfo of `info`.
    pub(crate) fn answer(&self, id_token: String, info: Value) {
        *self.token.lock().expect("the token") = json!({ "access_token": "synthetic-access", "token_type": "bearer", "expires_in": 240, "refresh_token": "synthetic-refresh", "id_token": id_token });
        *self.userinfo.lock().expect("the userinfo") = info;
    }
}

/// Reads the modulus and exponent of a PKCS #1 RSAPublicKey (RFC 8017 appendix A.1.1) in DER.
fn components(der: &[u8]) -> (&[u8], &[u8]) {
    // A DER length: short form, or 0x81 / 0x82 and one or two bytes.
    fn length(bytes: &[u8]) -> (usize, usize) {
        match bytes[0] {
            0x81 => (usize::from(bytes[1]), 2),
            0x82 => (usize::from(bytes[1]) << 8 | usize::from(bytes[2]), 3),
            short => (usize::from(short), 1),
        }
    }
    fn integer(bytes: &[u8]) -> (&[u8], &[u8]) {
        assert_eq!(bytes[0], 0x02, "an INTEGER");
        let (len, size) = length(&bytes[1..]);
        let value = &bytes[1 + size..1 + size + len];
        let value = value.strip_prefix(&[0]).unwrap_or(value);
        (value, &bytes[1 + size + len..])
    }
    assert_eq!(der[0], 0x30, "a SEQUENCE");
    let (_, size) = length(&der[1..]);
    let (n, rest) = integer(&der[1 + size..]);
    let (e, _) = integer(rest);
    (n, e)
}

/// The discovery document of a Congressus website, as the vendored one, on the test host.
pub(crate) fn discovery() -> Value {
    json!({
        "issuer": ISSUER,
        "authorization_endpoint": format!("{ISSUER}/oauth/authorize"),
        "token_endpoint": format!("{ISSUER}/oauth/token"),
        "userinfo_endpoint": format!("{ISSUER}/oauth/userinfo"),
        "jwks_uri": format!("{ISSUER}/.well-known/jwks.json"),
        "response_types_supported": ["code"],
        "code_challenge_methods_supported": ["S256"],
        "id_token_signing_alg_values_supported": ["RS256"],
        "token_endpoint_auth_methods_supported": ["client_secret_basic", "none"],
        "scopes_supported": ["openid", "profile", "email", "bank"],
        "subject_types_supported": ["public"],
    })
}

fn now() -> i64 {
    laravel::now().timestamp().as_second()
}

/// The claims of a Congressus ID token for member `sub` (Congressus kennisbank 2743284).
pub(crate) fn claims(sub: &str, nonce: &str) -> Value {
    json!({
        "iss": ISSUER, "sub": sub, "aud": CLIENT_ID,
        "exp": now() + 240, "iat": now(), "auth_time": now(),
        "nonce": nonce, "acr": "urn:c2id:acr:silver", "amr": ["pwd"], "name": "Lid Een",
    })
}

pub(crate) fn info(sub: &str, email: &str) -> Value {
    json!({ "sub": sub, "user_id": 1, "is_active": true, "name": "Lid Een", "email": email })
}

/// Connects the test issuer for the vereniging as its penningmeester.
pub(crate) async fn connect(app: &Application, vereniging: VerenigingId, pen: &User) {
    as_user(
        app.put(format!("{SETTINGS}/issuer")).form([
            ("kind", "congressus"),
            ("address", "leden.example.test"),
            ("client_id", CLIENT_ID),
            ("client_secret", SECRET),
        ]),
        vereniging,
        pen,
    )
    .await
    .assert_redirect_to(SETTINGS);
}

/// The query of the authorization request a response sends the browser to.
pub(crate) fn authorization(response: &TestResponse) -> HashMap<String, String> {
    let location = response.header("location").expect("a redirect");
    assert!(
        location.starts_with(&format!("{ISSUER}/oauth/authorize?")),
        "{location}"
    );
    url::Url::parse(location)
        .expect("a URL")
        .query_pairs()
        .map(|(name, value)| (name.into_owned(), value.into_owned()))
        .collect()
}

pub(crate) async fn callback(app: &Application, start: &TestResponse, query: &str) -> TestResponse {
    app.get(format!("/sign-in/issuer/callback?{query}"))
        .with_cookies_from(start)
        .await
}

/// Starts a sign-in at the vereniging's link and comes back with `id_token` and `info`.
pub(crate) async fn sign_in(app: &Application, idp: &Idp, sub: &str, email: &str) -> TestResponse {
    let start = app.get("/v/a").await;
    let request = authorization(&start);
    idp.answer(idp.sign(&claims(sub, &request["nonce"])), info(sub, email));
    callback(app, &start, &format!("code=c1&state={}", request["state"])).await
}

/// Asserts that a callback sent the browser to the sign-in page with `reason`.
async fn assert_reason(app: &Application, back: &TestResponse, reason: &str) {
    back.assert_redirect_to("/sign-in");
    let page = app.get("/sign-in").with_cookies_from(back).await;
    assert_eq!(page.assert_inertia().page().flash["issuer"], reason);
}

async fn users(vereniging: VerenigingId) -> laravel::Result<u64> {
    vereniging.scope(async || User::query().count().await).await
}

#[laravel::test]
async fn connects_a_congressus_issuer_from_its_discovery_document(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;

    connect(&app, a, &pen).await;

    let issuer = a.scope(async || Issuer::of(a).await).await?.expect("an issuer");
    assert_eq!(issuer.kind, IssuerKind::Congressus);
    assert_eq!(issuer.issuer, ISSUER);
    assert_eq!(issuer.token_endpoint, format!("{ISSUER}/oauth/token"));
    assert!(
        !issuer
            .client_secret
            .windows(SECRET.len())
            .any(|part| part == SECRET.as_bytes())
    );
    assert_eq!(a.scope(async || issuer.secret().await).await?, SECRET);
    http.assert_sent(|request| request.url() == format!("{ISSUER}/.well-known/openid-configuration"));
    let audited = a
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::IssuerConnected))
                .exists()
                .await
        })
        .await?;
    assert!(audited);

    // NOTE: ASVS 5.0 6.4.x and auth-security: the secret is write-only; the page never carries it.
    let page = as_user(app.get(SETTINGS), a, &pen).await;
    page.assert_ok();
    assert!(!page.text().contains(SECRET));
    assert_eq!(
        page.assert_inertia().prop("issuer").expect("the issuer")["issuer"],
        ISSUER
    );

    Ok(())
}

// NOTE: OpenID Connect Discovery 1.0 section 4.3: the issuer must serve the document that names it.
#[laravel::test]
async fn refuses_a_document_served_on_another_host_than_its_issuer(app: Application) -> laravel::Result<()> {
    let mut elsewhere = discovery();
    elsewhere["issuer"] = json!("https://other.example.test");
    let http = fake()
        .with(
            "www.vereniging.example.test/.well-known/openid-configuration",
            elsewhere,
        )
        .with("other.example.test/.well-known/openid-configuration", 404);
    let (a, pen) = vereniging(&app, "A").await?;

    as_user(
        app.put(format!("{SETTINGS}/issuer")).form([
            ("kind", "congressus"),
            ("address", "https://www.vereniging.example.test"),
            ("client_id", CLIENT_ID),
            ("client_secret", SECRET),
        ]),
        a,
        &pen,
    )
    .await
    .assert_redirect_back_with_errors(&["address"]);

    http.assert_sent(|request| request.url() == "https://other.example.test/.well-known/openid-configuration");
    assert!(a.scope(async || Issuer::of(a).await).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn refuses_a_document_whose_issuer_names_yet_another_one(app: Application) -> laravel::Result<()> {
    let mut first = discovery();
    first["issuer"] = json!("https://other.example.test");
    let mut second = discovery();
    second["issuer"] = json!("https://third.example.test");
    let _http = fake()
        .with("www.vereniging.example.test/.well-known/openid-configuration", first)
        .with("other.example.test/.well-known/openid-configuration", second);
    let (a, pen) = vereniging(&app, "A").await?;

    as_user(
        app.put(format!("{SETTINGS}/issuer")).form([
            ("kind", "congressus"),
            ("address", "www.vereniging.example.test"),
            ("client_id", CLIENT_ID),
            ("client_secret", SECRET),
        ]),
        a,
        &pen,
    )
    .await
    .assert_redirect_back_with_errors(&["address"]);
    assert!(a.scope(async || Issuer::of(a).await).await?.is_none());

    Ok(())
}

// NOTE: auth-security, SSRF: only https on a host name; no request goes out for any other address.
#[laravel::test]
async fn fetches_nothing_from_an_address_that_is_not_https_on_a_host_name(app: Application) -> laravel::Result<()> {
    let http = fake();
    let (a, pen) = vereniging(&app, "A").await?;

    for address in [
        "http://leden.example.test",
        "https://127.0.0.1",
        "https://[::1]",
        "https://169.254.169.254/latest",
        "https://user:pw@leden.example.test",
    ] {
        as_user(
            app.put(format!("{SETTINGS}/issuer")).form([
                ("kind", "generic"),
                ("address", address),
                ("client_id", CLIENT_ID),
                ("client_secret", SECRET),
            ]),
            a,
            &pen,
        )
        .await
        .assert_redirect_back_with_errors(&["address"]);
    }
    http.assert_not_sent(|request| !request.url().starts_with(&openbao()));

    Ok(())
}

// NOTE: RFC 8725 section 3.1 and #80: an issuer that offers only HS256 or `none` cannot connect.
#[laravel::test]
async fn refuses_an_issuer_without_an_accepted_algorithm_or_pkce(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let mut hs = discovery();
    hs["id_token_signing_alg_values_supported"] = json!(["HS256", "none"]);
    let mut plain = discovery();
    plain["code_challenge_methods_supported"] = json!(["plain"]);
    let mut implicit = discovery();
    implicit["response_types_supported"] = json!(["id_token"]);

    for document in [hs, plain, implicit] {
        let _http = fake().with("leden.example.test/.well-known/openid-configuration", document);
        as_user(
            app.put(format!("{SETTINGS}/issuer")).form([
                ("kind", "congressus"),
                ("address", ISSUER),
                ("client_id", CLIENT_ID),
                ("client_secret", SECRET),
            ]),
            a,
            &pen,
        )
        .await
        .assert_redirect_back_with_errors(&["address"]);
    }
    assert!(a.scope(async || Issuer::of(a).await).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn a_first_connection_needs_its_secret(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;

    as_user(
        app.put(format!("{SETTINGS}/issuer")).form([
            ("kind", "congressus"),
            ("address", ISSUER),
            ("client_id", CLIENT_ID),
            ("client_secret", ""),
        ]),
        a,
        &pen,
    )
    .await
    .assert_redirect_back_with_errors(&["client_secret"]);
    assert!(a.scope(async || Issuer::of(a).await).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_connects_an_issuer_or_a_domain(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let cast = Cast::new(&app, "A").await?;
    let form = [
        ("kind", "congressus"),
        ("address", ISSUER),
        ("client_id", CLIENT_ID),
        ("client_secret", SECRET),
    ];

    for actor in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(app.put(format!("{SETTINGS}/issuer")).form(form), cast.id, actor)
            .await
            .assert_forbidden();
        as_user(
            app.post(format!("{SETTINGS}/domains"))
                .form([("domain", "vereniging.example.test")]),
            cast.id,
            actor,
        )
        .await
        .assert_forbidden();
        as_user(app.delete(format!("{SETTINGS}/issuer")), cast.id, actor)
            .await
            .assert_forbidden();
    }
    for reader in [&cast.kascommissie, &cast.lid] {
        as_user(app.get(SETTINGS), cast.id, reader).await.assert_forbidden();
    }
    as_user(app.get(SETTINGS), cast.id, &cast.bestuurslid).await.assert_ok();
    assert!(cast.id.scope(async || Issuer::of(cast.id).await).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn another_vereniging_never_sees_or_changes_the_issuer_or_domains(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    connect(&app, a, &pen_a).await;
    let domain = a
        .scope(async || SignInDomain::add(&pen_a, "vereniging.example.test").await)
        .await?;

    let page = as_user(app.get(SETTINGS), b, &pen_b).await;
    assert_eq!(page.assert_inertia().prop("issuer"), Some(&Value::Null));
    assert_eq!(page.assert_inertia().prop("domains"), Some(&json!([])));
    as_user(app.put(format!("{SETTINGS}/domains/{}", domain.id)), b, &pen_b)
        .await
        .assert_not_found();
    as_user(app.delete(format!("{SETTINGS}/domains/{}", domain.id)), b, &pen_b)
        .await
        .assert_not_found();
    assert!(a.scope(async || Issuer::of(a).await).await?.is_some());

    Ok(())
}

// NOTE: OIDC Core 1.0 section 3.1.2.1 and RFC 7636 section 4.3: code flow, PKCE S256, state and nonce;
// ASVS 5.0 10.2.3: only the scopes OpenCash needs.
#[laravel::test]
async fn the_link_of_a_vereniging_with_an_issuer_goes_to_its_authorization_endpoint(
    app: Application,
) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;

    let request = authorization(&app.get("/v/a").await);
    assert_eq!(request["response_type"], "code");
    assert_eq!(request["client_id"], CLIENT_ID);
    assert_eq!(request["scope"], "openid email profile");
    assert_eq!(request["code_challenge_method"], "S256");
    assert_eq!(request["code_challenge"].len(), 43);
    assert_eq!(
        request["redirect_uri"],
        format!("{}/sign-in/issuer/callback", app_url())
    );
    assert!(request["state"].len() >= 32 && request["nonce"].len() >= 32);

    // The `bank` scope only while the vereniging prefills the IBAN (Congressus kennisbank 2637210).
    a.scope(async || {
        let mut issuer = Issuer::of(a).await?.expect("an issuer");
        update!(issuer { prefill_iban: true }).await.map(drop)
    })
    .await?;
    assert_eq!(
        authorization(&app.get("/v/a").await)["scope"],
        "openid email profile bank"
    );

    Ok(())
}

#[laravel::test]
async fn a_member_signs_in_with_one_factor_into_a_new_account_without_a_role(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let before = users(a).await?;

    let back = sign_in(&app, &idp, "1234", "lid@example.test").await;
    back.assert_redirect_to("/home");

    // NOTE: RFC 6749 section 2.3.1: client_secret_basic, and RFC 7636 section 4.5: the verifier.
    http.assert_sent(|request| {
        request.url() == format!("{ISSUER}/oauth/token")
            && request.has_header(
                "authorization",
                &format!(
                    "Basic {}",
                    base64::engine::general_purpose::STANDARD.encode(format!("{CLIENT_ID}:{SECRET}"))
                ),
            )
            && request.data()["code_verifier"]
                .as_str()
                .is_some_and(|verifier| verifier.len() == 43)
            && request.data()["grant_type"] == "authorization_code"
    });
    assert_eq!(users(a).await?, before + 1);
    let (user, role, audited) = a
        .scope(async || {
            let user = User::query().order_by(User::id.desc()).first_or_fail().await?;
            let role = user.role().await?;
            let audited = AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::SignedInWithOneFactor))
                .filter(AuditRecord::subject_id.eq(i64::from(user.id)))
                .exists()
                .await?;
            Ok((user, role, audited))
        })
        .await?;
    assert!(role.is_none());
    assert!(audited);
    assert_eq!(a.scope(async || user.person().await).await?.email, "lid@example.test");
    assert!(user.issuer_subject.is_some());

    app.get("/home").with_cookies_from(&back).await.assert_ok();

    // The same subject signs in again as the same account.
    sign_in(&app, &idp, "1234", "lid@example.test")
        .await
        .assert_redirect_to("/home");
    assert_eq!(users(a).await?, before + 1);

    Ok(())
}

// NOTE: ASVS 5.0 6.3.5 and the decision on #445: an issuer sign-in records its browser as the passkey
// sign-in does; the sign-in that makes the account sends no notice, a later one from another browser does.
#[laravel::test]
async fn an_issuer_sign_in_from_an_unknown_browser_tells_the_user(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let queue = queue::fake();

    let first = sign_in(&app, &idp, "77", "zeven@example.test").await;
    first.assert_redirect_to("/home");
    let known = first.cookie(DEVICE_COOKIE).expect("the device cookie");
    queue.assert_not_pushed::<UnknownDeviceNotice>();

    // The browser of the first sign-in is known.
    let start = app.get("/v/a").await;
    let request = authorization(&start);
    idp.answer(
        idp.sign(&claims("77", &request["nonce"])),
        info("77", "zeven@example.test"),
    );
    app.get(format!("/sign-in/issuer/callback?code=c1&state={}", request["state"]))
        .with_cookies_from(&start)
        .cookie(DEVICE_COOKIE, &known)
        .await
        .assert_redirect_to("/home");
    queue.assert_not_pushed::<UnknownDeviceNotice>();

    // Another browser is not.
    sign_in(&app, &idp, "77", "zeven@example.test")
        .await
        .assert_redirect_to("/home");
    queue.assert_pushed::<UnknownDeviceNotice>();

    Ok(())
}

// NOTE: ASVS 5.0 6.3.3 relaxation and 6.8.4 (ARCHITECTURE 4.4): a one-factor sign-in reaches only what
// a member without a role reaches, whatever role the account holds.
#[laravel::test]
async fn a_one_factor_sign_in_reaches_no_role_until_the_amr_proves_more(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    sign_in(&app, &idp, "77", "bestuur@example.test")
        .await
        .assert_redirect_to("/home");
    let user = a
        .scope(async || {
            let user = User::query().order_by(User::id.desc()).first_or_fail().await?;
            give_role(&pen, user.id, Grant::Bestuur).await?;
            Ok(user)
        })
        .await?;
    assert!(a.scope(async || user.role().await).await?.is_some());

    let one = sign_in(&app, &idp, "77", "bestuur@example.test").await;
    let home = app.get("/home").with_cookies_from(&one).await;
    assert_eq!(home.assert_ok().assert_inertia().prop("ledger"), Some(&Value::Null));
    app.get("/boekingen").with_cookies_from(&one).await.assert_forbidden();
    app.get(SETTINGS).with_cookies_from(&one).await.assert_forbidden();

    // RFC 8176: `mfa` proves more than one factor.
    let start = app.get("/v/a").await;
    let request = authorization(&start);
    let mut strong = claims("77", &request["nonce"]);
    strong["amr"] = json!(["pwd", "mfa"]);
    idp.answer(idp.sign(&strong), info("77", "bestuur@example.test"));
    let more = callback(&app, &start, &format!("code=c2&state={}", request["state"])).await;
    more.assert_redirect_to("/home");
    app.get("/boekingen").with_cookies_from(&more).await.assert_ok();
    let audited = a
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::SignedInWithMoreFactors))
                .exists()
                .await
        })
        .await?;
    assert!(audited);

    Ok(())
}

// NOTE: decision on #444 (2026-12-17): where every role needs a passkey that cannot be backed up, an
// issuer sign-in proves none, so even one of more factors reaches no role.
#[laravel::test]
async fn an_issuer_sign_in_reaches_no_role_where_a_hardware_key_is_required(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let _queue = queue::fake();
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    sign_in(&app, &idp, "88", "kas@example.test")
        .await
        .assert_redirect_to("/home");
    a.scope(async || {
        let user = User::query().order_by(User::id.desc()).first_or_fail().await?;
        give_role(&pen, user.id, Grant::Bestuur).await?;
        Vereniging::require_hardware_key(&pen, true).await
    })
    .await?;

    let start = app.get("/v/a").await;
    let request = authorization(&start);
    let mut strong = claims("88", &request["nonce"]);
    strong["amr"] = json!(["pwd", "mfa"]);
    idp.answer(idp.sign(&strong), info("88", "kas@example.test"));
    let more = callback(&app, &start, &format!("code=c2&state={}", request["state"])).await;
    more.assert_redirect_to("/home");
    app.get("/boekingen").with_cookies_from(&more).await.assert_forbidden();
    app.get("/home").with_cookies_from(&more).await.assert_ok();

    Ok(())
}

/// Starts a sign-in, lets `change` spoil the answer, and asserts that it is refused with nothing made.
async fn refused(
    app: &Application,
    idp: &Idp,
    a: VerenigingId,
    change: impl FnOnce(&HashMap<String, String>) -> (String, Value, String),
) -> laravel::Result<()> {
    let before = users(a).await?;
    let start = app.get("/v/a").await;
    let request = authorization(&start);
    let (id_token, info, query) = change(&request);
    idp.answer(id_token, info);
    let back = callback(app, &start, &query).await;
    back.assert_redirect_to("/sign-in");
    assert_reason(app, &back, "refused").await;
    app.get("/home").with_cookies_from(&back).await.assert_redirect();
    assert_eq!(users(a).await?, before);

    Ok(())
}

// NOTE: OIDC Core 1.0 section 3.1.3.7, RFC 6749 section 10.12 and RFC 9207: each check refuses alone.
#[laravel::test]
async fn refuses_every_answer_that_fails_a_check(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let ok = |request: &HashMap<String, String>| format!("code=c&state={}", request["state"]);
    let idp = &idp;
    let spoiled = |change: fn(&mut Value)| {
        move |request: &HashMap<String, String>| {
            let mut claims = claims("9", &request["nonce"]);
            change(&mut claims);
            (idp.sign(&claims), info("9", "negen@example.test"), ok(request))
        }
    };

    // The state of another sign-in.
    refused(&app, idp, a, |request| {
        (
            idp.sign(&claims("9", &request["nonce"])),
            info("9", "n@example.test"),
            "code=c&state=forged".to_owned(),
        )
    })
    .await?;
    // The issuer reports a refusal.
    refused(&app, idp, a, |request| {
        (
            String::new(),
            Value::Null,
            format!("error=access_denied&state={}", request["state"]),
        )
    })
    .await?;
    // An `iss` parameter of another issuer (RFC 9207 section 2.4).
    refused(&app, idp, a, |request| {
        (
            idp.sign(&claims("9", &request["nonce"])),
            info("9", "n@example.test"),
            format!("{}&iss=https%3A%2F%2Fevil.example.test", ok(request)),
        )
    })
    .await?;
    refused(&app, idp, a, spoiled(|c| c["nonce"] = json!("another"))).await?;
    refused(&app, idp, a, spoiled(|c| c["iss"] = json!("https://evil.example.test"))).await?;
    refused(&app, idp, a, spoiled(|c| c["aud"] = json!("another-client"))).await?;
    refused(&app, idp, a, spoiled(|c| c["exp"] = json!(now() - 3600))).await?;
    // Signed by another key.
    let stranger = Idp::new();
    refused(&app, idp, a, |request| {
        (
            stranger.sign(&claims("9", &request["nonce"])),
            info("9", "n@example.test"),
            ok(request),
        )
    })
    .await?;
    // A header that names HS256, or `none` with no signature (RFC 8725 section 3.1).
    refused(&app, idp, a, |request| {
        (
            idp.sign_as("HS256", &claims("9", &request["nonce"])),
            info("9", "n@example.test"),
            ok(request),
        )
    })
    .await?;
    refused(&app, idp, a, |request| {
        let header = b64(br#"{"alg":"none"}"#);
        let payload = b64(claims("9", &request["nonce"]).to_string().as_bytes());
        (format!("{header}.{payload}."), info("9", "n@example.test"), ok(request))
    })
    .await?;
    // A userinfo of another subject (OIDC Core 1.0 section 5.3.4).
    refused(&app, idp, a, |request| {
        (
            idp.sign(&claims("9", &request["nonce"])),
            info("10", "n@example.test"),
            ok(request),
        )
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn each_answer_works_once(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let start = app.get("/v/a").await;
    let request = authorization(&start);
    idp.answer(
        idp.sign(&claims("5", &request["nonce"])),
        info("5", "vijf@example.test"),
    );
    let query = format!("code=c&state={}", request["state"]);

    callback(&app, &start, &query).await.assert_redirect_to("/home");
    let again = callback(&app, &start, &query).await;
    again.assert_redirect_to("/sign-in");
    assert_reason(&app, &again, "refused").await;

    Ok(())
}

// NOTE: ASVS 5.0 6.8.1 and auth-security: an e-mail address never links an account.
#[laravel::test]
async fn an_address_that_signs_in_with_a_passkey_is_never_linked_by_e_mail(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let before = users(a).await?;

    let back = sign_in(&app, &idp, "1", "pen@example.test").await;
    back.assert_redirect_to("/sign-in");
    assert_reason(&app, &back, "email_taken").await;
    assert_eq!(users(a).await?, before);
    let pen_row = a.scope(async || User::find_or_fail(pen.id).await).await?;
    assert!(pen_row.issuer_subject.is_none());

    // Without an address the issuer gives, no account is made either.
    let start = app.get("/v/a").await;
    let request = authorization(&start);
    idp.answer(idp.sign(&claims("2", &request["nonce"])), json!({ "sub": "2" }));
    let back = callback(&app, &start, &format!("code=c&state={}", request["state"])).await;
    assert_reason(&app, &back, "no_email").await;
    assert_eq!(users(a).await?, before);

    Ok(())
}

// NOTE: auth-security: a generic issuer admits a first sign-in only at a proven domain, with the
// address verified by the issuer.
#[laravel::test]
async fn a_generic_issuer_admits_only_verified_addresses_at_a_proven_domain(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let dns = Arc::new(FakeDns::default());
    app.swap_as(Arc::clone(&dns) as Arc<dyn Dns>);
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    a.scope(async || {
        let mut issuer = Issuer::of(a).await?.expect("an issuer");
        update!(issuer {
            kind: IssuerKind::Generic
        })
        .await
        .map(drop)
    })
    .await?;
    let before = users(a).await?;

    let mut verified = info("3", "drie@vereniging.example.test");
    verified["email_verified"] = json!(true);
    let start = app.get("/v/a").await;
    let request = authorization(&start);
    idp.answer(idp.sign(&claims("3", &request["nonce"])), verified.clone());
    let back = callback(&app, &start, &format!("code=c&state={}", request["state"])).await;
    assert_reason(&app, &back, "not_admitted").await;
    assert_eq!(users(a).await?, before);

    let domain = a
        .scope(async || SignInDomain::add(&pen, "vereniging.example.test").await)
        .await?;
    dns.set(&domain.record_name(), &domain.record_value());
    as_user(app.put(format!("{SETTINGS}/domains/{}", domain.id)), a, &pen)
        .await
        .assert_redirect_to(SETTINGS);

    let mut unverified = verified.clone();
    unverified["email_verified"] = json!(false);
    let start = app.get("/v/a").await;
    let request = authorization(&start);
    idp.answer(idp.sign(&claims("3", &request["nonce"])), unverified);
    let back = callback(&app, &start, &format!("code=c&state={}", request["state"])).await;
    assert_reason(&app, &back, "not_admitted").await;
    assert_eq!(users(a).await?, before);

    let start = app.get("/v/a").await;
    let request = authorization(&start);
    idp.answer(idp.sign(&claims("3", &request["nonce"])), verified);
    callback(&app, &start, &format!("code=c&state={}", request["state"]))
        .await
        .assert_redirect_to("/home");
    assert_eq!(users(a).await?, before + 1);

    Ok(())
}

/// TXT records a test sets.
#[derive(Default)]
struct FakeDns {
    records: Mutex<HashMap<String, Vec<String>>>,
}

impl FakeDns {
    fn set(&self, name: &str, value: &str) {
        self.records
            .lock()
            .expect("the records")
            .entry(name.to_owned())
            .or_default()
            .push(value.to_owned());
    }
}

impl Dns for FakeDns {
    fn txt<'a>(&'a self, name: &'a str) -> Pin<Box<dyn Future<Output = laravel::Result<Vec<String>>> + Send + 'a>> {
        let found = self
            .records
            .lock()
            .expect("the records")
            .get(name)
            .cloned()
            .unwrap_or_default();
        Box::pin(async move { Ok(found) })
    }
}

// NOTE: ASVS 5.0 6.8.1 and 6.3.8: a domain routes only after its TXT proof, for one vereniging; every
// other address gets the passkey prompt.
#[laravel::test]
async fn a_proven_domain_routes_the_e_mail_page_to_its_issuer(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let dns = Arc::new(FakeDns::default());
    app.swap_as(Arc::clone(&dns) as Arc<dyn Dns>);
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    connect(&app, a, &pen_a).await;

    as_user(
        app.post(format!("{SETTINGS}/domains"))
            .form([("domain", "Vereniging.Example.Test")]),
        a,
        &pen_a,
    )
    .await
    .assert_redirect_to(SETTINGS);
    let domain = a.scope(async || SignInDomain::query().first_or_fail().await).await?;
    assert_eq!(domain.domain, "vereniging.example.test");

    let passkey = |response: TestResponse| {
        response.assert_redirect_to("/sign-in/passkey");
    };
    // Unproven: the passkey prompt.
    passkey(
        app.post("/sign-in")
            .form([("email", "wie@vereniging.example.test")])
            .await,
    );
    // A record without the token proves nothing.
    dns.set(&domain.record_name(), "opencash-domain-verification=wrong");
    as_user(app.put(format!("{SETTINGS}/domains/{}", domain.id)), a, &pen_a)
        .await
        .assert_redirect_back_with_errors(&["domain"]);
    dns.set(&domain.record_name(), &domain.record_value());
    as_user(app.put(format!("{SETTINGS}/domains/{}", domain.id)), a, &pen_a)
        .await
        .assert_redirect_to(SETTINGS);

    let routed = app
        .post("/sign-in")
        .form([("email", "wie@vereniging.example.test")])
        .await;
    authorization(&routed);
    // Another domain, and an unknown address at no domain, get the passkey prompt.
    passkey(app.post("/sign-in").form([("email", "wie@elders.example.test")]).await);
    passkey(app.post("/sign-in").form([("email", "wie@gmail.com")]).await);

    // Another vereniging cannot take the proven domain, even with the same record.
    let taken = b
        .scope(async || SignInDomain::add(&pen_b, "vereniging.example.test").await)
        .await?;
    dns.set(&taken.record_name(), &taken.record_value());
    as_user(app.put(format!("{SETTINGS}/domains/{}", taken.id)), b, &pen_b)
        .await
        .assert_redirect_back_with_errors(&["domain"]);

    // A removed domain routes no more.
    as_user(app.delete(format!("{SETTINGS}/domains/{}", domain.id)), a, &pen_a)
        .await
        .assert_redirect_to(SETTINGS);
    passkey(
        app.post("/sign-in")
            .form([("email", "wie@vereniging.example.test")])
            .await,
    );

    Ok(())
}

#[laravel::test]
async fn a_public_mail_domain_never_routes(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    for domain in ["gmail.com", "Outlook.com", "icloud.com.", "not a domain", "localhost"] {
        as_user(
            app.post(format!("{SETTINGS}/domains")).form([("domain", domain)]),
            a,
            &pen,
        )
        .await
        .assert_redirect_back_with_errors(&["domain"]);
    }
    assert_eq!(a.scope(async || SignInDomain::query().count().await).await?, 0);

    Ok(())
}

#[laravel::test]
async fn the_link_of_a_vereniging_without_an_issuer_keeps_the_passkey_prompt(app: Application) -> laravel::Result<()> {
    let http = fake();
    vereniging(&app, "A").await?;

    let page = app.get("/v/a").await;
    page.assert_ok().assert_inertia().component("Auth/Passkey");
    http.assert_not_sent(|request| !request.url().starts_with(&openbao()));

    Ok(())
}

#[laravel::test]
async fn removing_the_issuer_sends_the_link_back_to_the_passkey(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    authorization(&app.get("/v/a").await);

    as_user(app.delete(format!("{SETTINGS}/issuer")), a, &pen)
        .await
        .assert_redirect_to(SETTINGS);
    app.get("/v/a").await.assert_ok();
    let roles = a.scope(async || Role::current().count().await).await?;
    assert_eq!(roles, 1);

    Ok(())
}

/// Spoils the claims of an ID token.
type Spoiler = fn(&mut Value);

/// Asks a re-authentication from the passkeys page and comes back with an ID token `change` may
/// spoil; returns the callback's response.
async fn reauthenticated(
    app: &Application,
    idp: &Idp,
    session: &TestResponse,
    sub: &str,
    change: impl FnOnce(&mut Value),
) -> TestResponse {
    let start = app.post("/account/passkeys/issuer").with_cookies_from(session).await;
    let request = authorization(&start);
    // NOTE: OIDC Core 1.0 section 3.1.2.1: `prompt=login` and `max_age=0` ask an active re-authentication.
    assert_eq!(request["prompt"], "login");
    assert_eq!(request["max_age"], "0");
    let mut claims = claims(sub, &request["nonce"]);
    change(&mut claims);
    idp.answer(idp.sign(&claims), info(sub, "lid@example.test"));
    let back = callback(app, &start, &format!("code=c9&state={}", request["state"])).await;
    back.assert_redirect_to("/account/passkeys");
    back
}

async fn passkeys_page(app: &Application, session: &TestResponse) -> Value {
    let props = app
        .get("/account/passkeys")
        .with_cookies_from(session)
        .await
        .assert_inertia()
        .component("Account/Passkeys")
        .page()
        .props
        .clone();

    Value::Object(props)
}

async fn add_first(app: &Application, session: &TestResponse) -> TestResponse {
    let page = app.get("/account/passkeys").with_cookies_from(session).await;
    let add = page
        .assert_inertia()
        .prop("add")
        .cloned()
        .expect("the creation challenge");
    let body = json!({ "credential": Authenticator::new().create(&add, UP | UV), "name": "Telefoon" });
    app.post("/account/passkeys").with_cookies_from(&page).json(body).await
}

async fn passkeys(vereniging: VerenigingId) -> laravel::Result<u64> {
    vereniging.scope(async || Passkey::query().count().await).await
}

// NOTE: ASVS 5.0 7.5.1 and #475: a user who signs in through the issuer and holds no passkey adds the
// first after signing in again there.
#[laravel::test]
async fn an_issuer_user_adds_a_first_passkey_after_signing_in_again_there(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let _queue = queue::fake();
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let session = sign_in(&app, &idp, "1234", "lid@example.test").await;
    let before = passkeys(a).await?;

    let props = passkeys_page(&app, &session).await;
    assert!(props["confirm"].is_null());
    assert_eq!(props["issuer"], json!({ "reauthenticated": false }));
    add_first(&app, &session).await.assert_status(422);
    assert_eq!(passkeys(a).await?, before);

    let back = reauthenticated(&app, &idp, &session, "1234", |_| {}).await;
    assert_eq!(
        passkeys_page(&app, &back).await["issuer"],
        json!({ "reauthenticated": true })
    );
    let added = add_first(&app, &back).await;
    added.assert_redirect_to("/account/passkeys");
    assert_eq!(passkeys(a).await?, before + 1);

    // The proof works once, and a user with a passkey signs in afresh with it.
    let props = passkeys_page(&app, &added).await;
    assert!(props["issuer"].is_null());
    assert!(!props["confirm"].is_null());

    Ok(())
}

// NOTE: OIDC Core 1.0 section 3.1.2.1 (`max_age`) and section 3.1.3.7: the token of a re-authentication
// proves a sign-in since the request, of the same issuer identity.
#[laravel::test]
async fn a_re_authentication_without_a_fresh_auth_time_or_of_another_member_is_refused(
    app: Application,
) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let session = sign_in(&app, &idp, "1234", "lid@example.test").await;
    sign_in(&app, &idp, "5678", "ander@example.test")
        .await
        .assert_redirect_to("/home");

    let spoilers: [(&str, Spoiler); 3] = [
        ("1234", |claims| {
            claims.as_object_mut().expect("claims").remove("auth_time");
        }),
        ("1234", |claims| claims["auth_time"] = json!(now() - 3600)),
        ("5678", |_| {}),
    ];
    for (sub, change) in spoilers {
        let back = reauthenticated(&app, &idp, &session, sub, change).await;
        let page = app.get("/account/passkeys").with_cookies_from(&back).await;
        let inertia = page.assert_inertia();
        assert_eq!(inertia.page().flash["issuer"], "refused");
        assert_eq!(inertia.prop("issuer"), Some(&json!({ "reauthenticated": false })));
        add_first(&app, &back).await.assert_status(422);
    }
    assert_eq!(passkeys(a).await?, 0);

    Ok(())
}

#[laravel::test]
async fn only_a_user_who_signs_in_through_the_issuer_is_sent_there_again(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, other) = vereniging(&app, "B").await?;
    connect(&app, a, &pen).await;

    // A passkey user of the vereniging with the issuer, and one of another vereniging.
    for (vereniging, user) in [(a, &pen), (b, &other)] {
        as_user(app.post("/account/passkeys/issuer"), vereniging, user)
            .await
            .assert_not_found();
    }
    assert_eq!(
        as_user(app.get("/account/passkeys"), a, &pen)
            .await
            .assert_inertia()
            .prop("issuer"),
        Some(&Value::Null)
    );
    app.post("/account/passkeys/issuer")
        .await
        .assert_redirect_to("/sign-in");
    http.assert_not_sent(|request| request.url().starts_with(&format!("{ISSUER}/oauth/token")));

    Ok(())
}

#[laravel::test]
async fn a_signed_in_browser_never_completes_a_sign_in_through_the_callback(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let session = sign_in(&app, &idp, "1234", "lid@example.test").await;

    let back = callback(&app, &session, "code=c&state=s").await;
    back.assert_redirect_to("/home");

    Ok(())
}
