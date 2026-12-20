// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Sign-in through a vereniging's own OIDC issuer, against an issuer the HTTP fake plays: discovery,
//! the code flow with PKCE, the ID token checks, the account by issuer and `sub`, the one-factor
//! scope, the settings and the routing of a proven domain.

use std::cell::RefCell;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use app::config::services::OpenBao;
use app::mail::{InvitationMail, SendInvitation, UnknownDeviceNotice};
use app::models::{
    AuditAction, AuditRecord, DEVICE_COOKIE, Dns, Grant, Invitation, Issuer, IssuerKind, Offer, Passkey, Role,
    RoleKind, SignInDomain, User, Vereniging, VerenigingId,
};
use aws_lc_rs::rand::SystemRandom;
// pq-exempt: a test issuer signs with RS256, the algorithm OIDC Core 1.0 section 15.1 requires and Congressus offers (ARCHITECTURE 4.4, #80).
use aws_lc_rs::rsa::KeySize;
// pq-exempt: as above.
use aws_lc_rs::signature::{KeyPair, RSA_PKCS1_SHA256, RsaKeyPair};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::http::client::{self, Request};
use laravel::mail;
use laravel::model::update;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::roles::{Cast, as_user};
use crate::sign_in::{Authenticator, UP, UV, app_url};
use crate::verenigingen::{give_role, vereniging};

mod connection;
mod domain_members;
mod domains;
pub(crate) mod link;
mod members;
mod picker;
mod providers;
mod reauthentication;
mod sign_in;
mod switch;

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

    /// Answers the next exchange as an issuer that gives no refresh token (RFC 6749 section 5.1).
    pub(crate) fn withhold_refresh_token(&self) {
        let mut token = self.token.lock().expect("the token");
        token.as_object_mut().expect("a token answer").remove("refresh_token");
    }

    /// Answers the next exchange with an ID token of `claims` and the userinfo of `info`.
    pub(crate) fn answer(&self, id_token: String, info: Value) {
        *self.token.lock().expect("the token") = json!({ "access_token": "synthetic-access", "token_type": "bearer", "expires_in": 240, "refresh_token": "synthetic-refresh", "id_token": id_token });
        *self.userinfo.lock().expect("the userinfo") = info;
    }
}

/// Reads the modulus and exponent of a PKCS #1 RSAPublicKey (RFC 8017 appendix A.1.1) in DER.
pub(crate) fn components(der: &[u8]) -> (&[u8], &[u8]) {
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

/// Connects the test issuer for the vereniging as its penningmeester, and confirms it as the
/// penningmeester's test sign-in does.
pub(crate) async fn connect(app: &Application, vereniging: VerenigingId, pen: &User) {
    connect_untested(app, vereniging, pen).await;
    vereniging
        .scope(async || {
            let mut issuer = Issuer::of(vereniging).await?.expect("the issuer");
            update!(issuer {
                confirmed_at: Some(laravel::now().timestamp()),
            })
            .await
        })
        .await
        .expect("the confirmed issuer");
}

/// Turns the vereniging's issuer into a generic one, which takes domains.
pub(crate) async fn make_generic(vereniging: VerenigingId) -> laravel::Result<()> {
    vereniging
        .scope(async || {
            let mut issuer = Issuer::of(vereniging).await?.expect("an issuer");
            update!(issuer {
                kind: IssuerKind::Generic
            })
            .await
            .map(drop)
        })
        .await
}

/// Connects the test issuer for the vereniging as its penningmeester, before any sign-in through it.
pub(crate) async fn connect_untested(app: &Application, vereniging: VerenigingId, pen: &User) {
    as_user(
        app.put(format!("{SETTINGS}/issuer")).form([
            ("provider", "congressus"),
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

/// Starts a sign-in at the issuer: by "Inloggen via je vereniging" with the vereniging of the
/// address's account, or by the e-mail page for an address at a verified domain without one.
pub(crate) async fn start(app: &Application, email: &str) -> TestResponse {
    let accounts = User::signing_in(email).await.expect("the lookup");
    match accounts.first() {
        Some(user) => pick(app, user.vereniging_id).await,
        None => app.post("/sign-in").form([("email", email)]).await,
    }
}

/// Picks a vereniging in "Inloggen via je vereniging".
pub(crate) async fn pick(app: &Application, vereniging: VerenigingId) -> TestResponse {
    app.post("/sign-in/verenigingen")
        .json(json!({ "vereniging": i64::from(vereniging) }))
        .await
}

/// Signs in with `email` on the sign-in page and comes back from the issuer as `sub`.
pub(crate) async fn sign_in(app: &Application, idp: &Idp, sub: &str, email: &str) -> TestResponse {
    let start = start(app, email).await;
    let request = authorization(&start);
    idp.answer(idp.sign(&claims(sub, &request["nonce"])), info(sub, email));
    callback(app, &start, &format!("code=c1&state={}", request["state"])).await
}

/// Invites `email` into the vereniging as a member without a role, and returns the user and the
/// path of the invitation link.
pub(crate) async fn invite(
    app: &Application,
    vereniging: VerenigingId,
    email: &str,
) -> laravel::Result<(User, String)> {
    let queue = queue::fake();
    let user = vereniging
        .scope(async || {
            let user = User::register(vereniging, "Lid Een", email).await?;
            Invitation::from_console(&user, Offer::Member, "test").await?;
            Ok(user)
        })
        .await?;

    Ok((user, sent_link(app, &queue, email).await))
}

/// Runs the last queued invitation e-mail and returns the path of the link it carries.
pub(crate) async fn sent_link(app: &Application, queue: &queue::QueueFake, email: &str) -> String {
    let pushed = queue.pushed::<SendInvitation>();
    let job = pushed.last().expect("an invitation").job();
    let mail = mail::fake();
    app.job(SendInvitation { ..*job }).await.assert_succeeded();
    let link = RefCell::new(String::new());
    mail.assert_sent_where::<InvitationMail>(|sent| {
        *link.borrow_mut() = sent.mailable().enrol().trim_start_matches(&app_url()).to_owned();
        sent.has_to(email)
    });

    link.into_inner()
}

/// Opens an invitation link and starts its sign-in at the issuer.
pub(crate) async fn accept_through_issuer(app: &Application, link: &str) -> TestResponse {
    let page = app.get(link).await;
    let action = page
        .assert_ok()
        .assert_inertia()
        .prop("issuer")
        .expect("the issuer button")["action"]
        .as_str()
        .expect("the button's address")
        .trim_start_matches(&app_url())
        .to_owned();
    app.post(action).with_cookies_from(&page).await
}

/// Invites `email` and accepts the invitation through the issuer as `sub`, which links the two.
pub(crate) async fn join(
    app: &Application,
    idp: &Idp,
    vereniging: VerenigingId,
    sub: &str,
    email: &str,
) -> TestResponse {
    let (_, link) = invite(app, vereniging, email).await.expect("an invitation");
    let start = accept_through_issuer(app, &link).await;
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
