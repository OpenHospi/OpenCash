// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Linking a vereniging's bank accounts through Ponto Connect, against a Ponto the HTTP fake plays
//! with synthetic answers shaped as the Ponto Connect v2 API reference's examples: the
//! authorization request with PKCE, the code exchange, the organisation and its accounts, the
//! roles and verenigingen that may not, and the end of the integration on disconnect.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::OnceLock;

use app::config::services::OpenBao;
use app::models::{
    AuditAction, AuditRecord, PontoAccount, PontoConnection, Vereniging, VerenigingId, VerenigingStatus,
};
use aws_lc_rs::digest::{SHA256, digest};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::http::Method;
use laravel::http::client::{self, Request};
use laravel::model::update;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use pkcs8::PrivateKeyInfoRef;
use pkcs8::der::pem::{self, LineEnding};
use pkcs8::pkcs5::pbes2;
use serde_json::{Value, json};

use crate::bank_import::{iban, register};
use crate::roles::{Cast, as_user};
use crate::verenigingen::vereniging;

const CLIENT_ID: &str = "00000000-0000-4000-8000-00000000c11d";
const CLIENT_SECRET: &str = "synthetic-client-secret";
pub(crate) const APPLICATION_ID: &str = "00000000-0000-4000-8000-0000000a9901";
pub(crate) const ORGANIZATION: &str = "00000000-0000-4000-8000-000000000a01";
pub(crate) const OTHER_ORGANIZATION: &str = "00000000-0000-4000-8000-000000000b02";
pub(crate) const ACCOUNT: &str = "00000000-0000-4000-8000-0000000acc01";
pub(crate) const REFRESH: &str = "SyntheticPontoRefreshToken01.signature";
const ACCESS: &str = "SyntheticPontoAccessToken01.signature";
pub(crate) const API: &str = "api.ponto.example.test/ponto-connect";
const AUTHORIZE: &str = "https://authorize.ponto.example.test/oauth2/auth";
pub(crate) const SETTINGS: &str = "/settings/koppelingen/ponto";
pub(crate) const PONTO: &str = "/integrations/ponto";
const PASSPHRASE: &str = "synthetic-passphrase";

/// A self-signed certificate and its PKCS#8 key, generated for this test run, written plain and
/// encrypted with [`PASSPHRASE`].
struct Certificate {
    certificate: PathBuf,
    key: PathBuf,
    encrypted_key: PathBuf,
}

fn certificate() -> &'static Certificate {
    static CERTIFICATE: OnceLock<Certificate> = OnceLock::new();
    CERTIFICATE.get_or_init(|| {
        let generated =
            rcgen::generate_simple_self_signed(["opencash.example.test".to_owned()]).expect("a certificate");
        let folder = std::env::temp_dir().join(format!("opencash-ponto-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let key_pem =
            pem::encode_string("PRIVATE KEY", LineEnding::LF, &generated.signing_key.serialize_der()).expect("PEM");
        let der = generated.signing_key.serialize_der();
        let info = PrivateKeyInfoRef::try_from(der.as_slice()).expect("a PKCS#8 key");
        let params = pbes2::Parameters::generate_pbkdf2_sha256_aes256cbc(2048, &[7; 16], [9; 16]).expect("parameters");
        let encrypted = info
            .encrypt_with_params(params, PASSPHRASE)
            .expect("an encrypted key")
            .to_pem("ENCRYPTED PRIVATE KEY", LineEnding::LF)
            .expect("PEM");
        let files = Certificate {
            certificate: folder.join("certificate.pem"),
            key: folder.join("private_key.pem"),
            encrypted_key: folder.join("encrypted_key.pem"),
        };
        std::fs::write(
            &files.certificate,
            pem::encode_string("CERTIFICATE", LineEnding::LF, generated.cert.der()).expect("PEM"),
        )
        .expect("written");
        std::fs::write(&files.key, key_pem).expect("written");
        std::fs::write(&files.encrypted_key, encrypted.as_bytes()).expect("written");
        files
    })
}

/// The settings of a synthetic Ponto Connect application whose private key is `key`.
fn settings(key: &std::path::Path, passphrase: &str) -> Vec<(&'static str, String)> {
    let path = |path: &std::path::Path| path.to_str().expect("UTF-8").to_owned();
    vec![
        ("PONTO_CLIENT_ID", CLIENT_ID.to_owned()),
        ("PONTO_CLIENT_SECRET", CLIENT_SECRET.to_owned()),
        ("PONTO_APPLICATION_ID", APPLICATION_ID.to_owned()),
        ("PONTO_CERTIFICATE_PATH", path(&certificate().certificate)),
        ("PONTO_PRIVATE_KEY_PATH", path(key)),
        ("PONTO_PRIVATE_KEY_PASSPHRASE", passphrase.to_owned()),
        ("PONTO_CA_CHAIN_PATH", String::new()),
        ("PONTO_API_URL", "https://api.ponto.example.test/".to_owned()),
        ("PONTO_AUTHORIZATION_URL", AUTHORIZE.to_owned()),
    ]
}

/// The settings of [`with_ponto`], for an application on a database of its own.
pub(crate) fn ponto_settings() -> Vec<(&'static str, String)> {
    settings(&certificate().key, "")
}

fn configured(key: &std::path::Path, passphrase: &str) -> laravel::foundation::ApplicationBuilder {
    app::testing::configure().with_envs(settings(key, passphrase))
}

pub(crate) fn with_ponto() -> Application {
    configured(&certificate().key, "").create()
}

fn with_encrypted_key() -> Application {
    configured(&certificate().encrypted_key, PASSPHRASE).create()
}

fn without_ponto() -> Application {
    app::testing::configure().with_env("PONTO_CLIENT_ID", "").create()
}

/// The idempotency key of a request to the API Hub, when it carries a UUID v4 as one.
// NOTE: Isabel API Hub API reference, "Idempotency": `Ibanity-Idempotency-Key`, a UUID v4.
pub(crate) fn idempotency_key(request: &Request) -> Option<String> {
    request
        .header("ibanity-idempotency-key")
        .and_then(|key| laravel::str::Uuid::parse_str(key).ok())
        .filter(|key| key.get_version_num() == 4)
        .map(|key| key.to_string())
}

/// Ponto's token answer with `scope`, the scopes Ponto granted.
pub(crate) fn tokens(scope: &str) -> Value {
    json!({
        "access_token": ACCESS,
        "expires_in": 1800,
        "refresh_token": REFRESH,
        "scope": scope,
        "token_type": "bearer",
    })
}

/// An account of the integration's scope, shaped as "List Accounts" of the v2 API reference.
pub(crate) fn account(id: &str, reference: &str) -> Value {
    account_in(id, reference, "IBAN", "EUR")
}

/// A card account on IBAN `reference`.
fn card(id: &str, reference: &str) -> Value {
    let mut card = account(id, reference);
    card["attributes"]["subtype"] = json!("card");
    card
}

/// An account with a reference of `reference_type` held in `currency`.
fn account_in(id: &str, reference: &str, reference_type: &str, currency: &str) -> Value {
    json!({
        "type": "account",
        "id": id,
        "attributes": {
            "reference": reference,
            "referenceType": reference_type,
            "currency": currency,
            "description": "Synthetische rekening",
            "product": "Current account",
            "subtype": "checking",
            "holderName": "Synthetische Studievereniging",
            "currentBalance": -465.33,
            "availableBalance": -465.33,
            "deprecated": false,
            "authorizedAt": "2027-01-04T09:00:00.000Z",
            "authorizationExpirationExpectedAt": "2027-04-04T09:00:00.000Z",
            "internalReference": "00000000-0000-4000-8000-0000000f1e01",
        },
        "meta": { "synchronizedAt": "2027-01-04T09:00:00.000Z", "availability": "available" },
    })
}

/// Fakes Ponto with `tokens` at its token endpoint, the organisation `organization` and
/// `accounts`; the key service runs for real.
pub(crate) fn ponto(
    tokens: impl Into<client::FakeHandler>,
    organization: &str,
    accounts: Vec<Value>,
) -> client::HttpFake {
    ponto_after(client::fake(), tokens, organization, accounts)
}

/// The synchronization every read with a customer's address asks Ponto for.
pub(crate) const SYNCHRONIZATION: &str = "00000000-0000-4000-8000-0000000575c1";

/// Ponto's answer on synchronization `SYNCHRONIZATION` in `status`.
fn synchronization(status: &str) -> Value {
    json!({ "data": {
        "type": "synchronization",
        "id": SYNCHRONIZATION,
        "attributes": { "status": status, "errors": [], "resourceType": "account", "subtype": "accountTransactions" },
    } })
}

/// Adds Ponto's routes of [`ponto`] after the routes `fake` already matches first: every account
/// without transactions, and each synchronization succeeds.
pub(crate) fn ponto_after(
    fake: client::HttpFake,
    tokens: impl Into<client::FakeHandler>,
    organization: &str,
    accounts: Vec<Value>,
) -> client::HttpFake {
    let openbao = laravel::config()
        .section::<OpenBao>()
        .address
        .trim_end_matches('/')
        .to_owned();
    fake.allow_stray_requests([format!("{openbao}/*")])
        .with(&format!("{API}/oauth2/token"), tokens)
        .with(
            &format!("{API}/userinfo"),
            json!({ "sub": organization, "name": "Synthetische Studievereniging", "onboardingComplete": true }),
        )
        .with(
            &format!("{API}/accounts/*/transactions*"),
            json!({ "data": [], "links": {}, "meta": { "paging": { "limit": 100 } } }),
        )
        .with(&format!("{API}/synchronizations/*"), synchronization("success"))
        .with(&format!("{API}/synchronizations"), synchronization("pending"))
        .with(
            &format!("{API}/accounts*"),
            json!({ "data": accounts, "links": {}, "meta": { "paging": { "limit": 100 } } }),
        )
        .with(
            &format!("{API}/organizations/*/integration"),
            json!({ "data": { "type": "integration", "id": "00000000-0000-4000-8000-00000000171e" } }),
        )
}

/// The query of the authorization request a response sends the browser to.
fn authorization(response: &TestResponse) -> HashMap<String, String> {
    let location = response.header("location").expect("a redirect to Ponto");
    assert!(location.starts_with(&format!("{AUTHORIZE}?")), "{location}");
    url::Url::parse(location)
        .expect("a URL")
        .query_pairs()
        .map(|(name, value)| (name.into_owned(), value.into_owned()))
        .collect()
}

async fn callback(
    app: &Application,
    start: &TestResponse,
    vereniging: VerenigingId,
    pen: &app::models::User,
    query: &str,
) -> TestResponse {
    as_user(
        app.get(format!("{PONTO}/callback?{query}")).with_cookies_from(start),
        vereniging,
        pen,
    )
    .await
}

/// Links Ponto for `pen` and returns the callback's response.
pub(crate) async fn connect(app: &Application, vereniging: VerenigingId, pen: &app::models::User) -> TestResponse {
    let start = as_user(app.post(PONTO), vereniging, pen).await;
    let state = authorization(&start)["state"].clone();
    callback(
        app,
        &start,
        vereniging,
        pen,
        &format!("code=SyntheticCode01&state={state}"),
    )
    .await
}

async fn outcome(app: &Application, back: &TestResponse, vereniging: VerenigingId, pen: &app::models::User) -> Value {
    back.assert_redirect_to(SETTINGS);
    let page = as_user(app.get(SETTINGS).with_cookies_from(back), vereniging, pen).await;
    page.assert_inertia().page().flash["ponto"].clone()
}

pub(crate) async fn connection(vereniging: VerenigingId) -> laravel::Result<Option<PontoConnection>> {
    vereniging.scope(async || PontoConnection::of(vereniging).await).await
}

pub(crate) async fn accounts(vereniging: VerenigingId) -> laravel::Result<Vec<PontoAccount>> {
    vereniging.scope(async || PontoAccount::of(vereniging).await).await
}

async fn set_status(vereniging: VerenigingId, status: VerenigingStatus) -> laravel::Result<()> {
    vereniging
        .scope(async || {
            let mut row = Vereniging::find_or_fail(vereniging).await?;
            update!(row { status }).await.map(drop)
        })
        .await
}

pub(crate) async fn actions(vereniging: VerenigingId, action: AuditAction) -> laravel::Result<u64> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(action))
                .count()
                .await
        })
        .await
}

// NOTE: Ponto Connect v2 services, "Access Authorization", and API reference, "Request Initial
// Tokens" and "Get User Info": the authorization request with PKCE S256, the code exchanged with
// the verifier, and the organisation id recorded at once.
#[laravel::test(app = with_ponto)]
async fn the_penningmeester_links_ponto_and_the_token_stays_encrypted(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    register(&app, a, &pen, 1).await.assert_redirect();
    let http = ponto(
        tokens("ai name offline_access"),
        ORGANIZATION,
        vec![
            account(ACCOUNT, &iban(1)),
            // A card account OpenCash does not register by itself.
            card("00000000-0000-4000-8000-0000000acc02", &iban(2)),
            // The same IBAN's pocket in another currency, as the sandbox bank offers one.
            account_in("00000000-0000-4000-8000-0000000acc03", &iban(1), "IBAN", "GBP"),
            account_in(
                "00000000-0000-4000-8000-0000000acc04",
                "lid@example.test",
                "Email",
                "EUR",
            ),
        ],
    );

    let start = as_user(app.post(PONTO), a, &pen).await;
    let request = authorization(&start);
    assert_eq!(request["client_id"], CLIENT_ID);
    assert_eq!(request["response_type"], "code");
    assert_eq!(request["scope"], "ai name offline_access");
    assert_eq!(request["code_challenge_method"], "S256");
    assert_eq!(request["language"], "nl");
    assert!(request["redirect_uri"].ends_with("/integrations/ponto/callback"));
    assert!(request["state"].len() >= 32);
    let challenge = request["code_challenge"].clone();

    let back = callback(
        &app,
        &start,
        a,
        &pen,
        &format!("code=SyntheticCode01&state={}", request["state"]),
    )
    .await;
    assert_eq!(outcome(&app, &back, a, &pen).await, "connected");

    // NOTE: RFC 7636 section 4.6: the verifier sent with the code hashes to the challenge.
    http.assert_sent(|request: &Request| {
        let verifier = request.data()["code_verifier"].as_str().unwrap_or_default().to_owned();
        request.method() == Method::POST
            && request.url() == format!("https://{API}/oauth2/token")
            && request
                .header("authorization")
                .is_some_and(|value| value.starts_with("Basic "))
            && request.data()["grant_type"] == "authorization_code"
            && request.data()["code"] == "SyntheticCode01"
            && request.data()["client_id"] == CLIENT_ID
            && idempotency_key(request).is_some()
            && URL_SAFE_NO_PAD.encode(digest(&SHA256, verifier.as_bytes())) == challenge
    });
    http.assert_sent(|request: &Request| {
        request.url().starts_with(&format!("https://{API}/accounts"))
            && request.has_header("authorization", &format!("Bearer {ACCESS}"))
            && request.has_header("accept", "application/vnd.api+json")
    });
    let stored = connection(a).await?.expect("a connection");
    assert!(
        !stored
            .refresh_token
            .windows(REFRESH.len())
            .any(|part| part == REFRESH.as_bytes())
    );
    assert_eq!(a.scope(async || stored.decrypt_refresh_token().await).await?, REFRESH);
    assert_eq!(stored.organization_id.to_string(), ORGANIZATION);
    assert_eq!(stored.connected_by, pen.id);
    assert_eq!(actions(a, AuditAction::PontoConnected).await?, 1);
    let linked = accounts(a).await?;
    assert_eq!(linked.len(), 4);
    assert!(linked[0].bank_account_id.is_some(), "the registered IBAN links");
    assert!(
        linked[1].bank_account_id.is_none(),
        "a card account the vereniging did not register links to nothing"
    );
    assert!(
        linked[2].bank_account_id.is_none(),
        "a pocket in another currency never links to the euro bank account"
    );
    assert!(linked[3].iban.is_none(), "a reference that is no IBAN is not kept");
    assert_eq!(linked[3].reference_type, "Email");
    let sealed = linked[0].iban.as_deref().expect("an IBAN");
    assert!(!sealed.windows(iban(1).len()).any(|part| part == iban(1).as_bytes()));

    let page = as_user(app.get(SETTINGS), a, &pen).await;
    let props = page.assert_inertia().prop("details").cloned().expect("the connection");
    assert_eq!(props["organization"], "Synthetische Studievereniging");
    let statuses: Vec<&Value> = (0..4).map(|n| &props["accounts"][n]["status"]).collect();
    assert_eq!(
        statuses,
        [
            &json!("registered"),
            &json!("unregistered"),
            &json!("notEuro"),
            &json!("noIban")
        ]
    );
    assert_eq!(props["accounts"][3]["label"], "Email");
    let text = page.text();
    for kept_out in [REFRESH, ACCESS, iban(1).as_str(), iban(2).as_str(), "lid@example.test"] {
        assert!(!text.contains(kept_out), "the page holds a value it must not show");
    }

    Ok(())
}

// NOTE: RFC 6749 section 10.12: an answer whose `state` this session did not send is refused, and a
// pending state is used once.
#[laravel::test(app = with_ponto)]
async fn an_answer_without_this_sessions_state_links_nothing(app: Application) -> laravel::Result<()> {
    let http = ponto(tokens("ai name offline_access"), ORGANIZATION, vec![]);
    let (a, pen) = vereniging(&app, "A").await?;
    let start = as_user(app.post(PONTO), a, &pen).await;
    let state = authorization(&start)["state"].clone();

    let forged = callback(&app, &start, a, &pen, "code=SyntheticCode01&state=forged").await;
    assert_eq!(outcome(&app, &forged, a, &pen).await, "invalid");
    let late = callback(&app, &start, a, &pen, &format!("code=SyntheticCode01&state={state}")).await;
    assert_eq!(outcome(&app, &late, a, &pen).await, "invalid");

    http.assert_not_sent(|request: &Request| request.url().contains("oauth2/token"));
    assert!(connection(a).await?.is_none());

    Ok(())
}

#[laravel::test(app = with_ponto)]
async fn a_declined_narrowed_or_refused_authorization_links_nothing(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let _http = ponto(tokens("ai name offline_access"), ORGANIZATION, vec![]);
        let start = as_user(app.post(PONTO), a, &pen).await;
        let state = authorization(&start)["state"].clone();
        let back = callback(&app, &start, a, &pen, &format!("error=access_denied&state={state}")).await;
        assert_eq!(outcome(&app, &back, a, &pen).await, "denied");
    }
    {
        let _http = ponto(tokens("ai offline_access"), ORGANIZATION, vec![]);
        assert_eq!(outcome(&app, &connect(&app, a, &pen).await, a, &pen).await, "scopes");
    }
    {
        // NOTE: RFC 6749 section 5.2: a spent or unknown code answers `invalid_grant`.
        let _http = ponto(
            client::response()
                .status(400)
                .header("ibanity-request-id", "00000000-0000-4000-8000-0000000e4401")
                .json(json!({ "error": "invalid_grant" })),
            ORGANIZATION,
            vec![],
        );
        assert_eq!(outcome(&app, &connect(&app, a, &pen).await, a, &pen).await, "refused");
    }
    {
        let _http = ponto(client::failed_connection(), ORGANIZATION, vec![]);
        assert_eq!(
            outcome(&app, &connect(&app, a, &pen).await, a, &pen).await,
            "unreachable"
        );
    }
    assert!(connection(a).await?.is_none());
    assert_eq!(actions(a, AuditAction::PontoConnected).await?, 0);

    Ok(())
}

#[laravel::test(app = with_ponto)]
async fn only_the_penningmeester_links_or_unlinks_ponto(app: Application) -> laravel::Result<()> {
    let http = ponto(tokens("ai name offline_access"), ORGANIZATION, vec![]);
    let cast = Cast::new(&app, "A").await?;

    for actor in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(app.post(PONTO), cast.id, actor).await.assert_forbidden();
        as_user(app.delete(PONTO), cast.id, actor).await.assert_forbidden();
        let start = as_user(app.post(PONTO), cast.id, &cast.pen).await;
        let state = authorization(&start)["state"].clone();
        as_user(
            app.get(format!("{PONTO}/callback?code=SyntheticCode01&state={state}"))
                .with_cookies_from(&start),
            cast.id,
            actor,
        )
        .await
        .assert_forbidden();
    }
    let page = as_user(app.get(SETTINGS), cast.id, &cast.bestuurslid).await;
    assert_eq!(page.assert_inertia().prop("canEdit"), Some(&json!(false)));
    assert!(connection(cast.id).await?.is_none());
    http.assert_not_sent(|request: &Request| request.url().contains("oauth2/token"));

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.3 and ASVS 5.0 8.3.1: a vereniging the OpenCash team has not
// approved reaches no third party, enforced by the policy.
#[laravel::test(app = with_ponto)]
async fn a_vereniging_that_is_not_approved_cannot_link_ponto(app: Application) -> laravel::Result<()> {
    let http = ponto(tokens("ai name offline_access"), ORGANIZATION, vec![]);
    let (a, pen) = vereniging(&app, "A").await?;

    for status in [
        VerenigingStatus::Pending,
        VerenigingStatus::Rejected,
        VerenigingStatus::Suspended,
    ] {
        set_status(a, status).await?;
        as_user(app.post(PONTO), a, &pen).await.assert_forbidden();
    }
    set_status(a, VerenigingStatus::Active).await?;
    let start = as_user(app.post(PONTO), a, &pen).await;
    let state = authorization(&start)["state"].clone();
    set_status(a, VerenigingStatus::Pending).await?;
    callback(&app, &start, a, &pen, &format!("code=SyntheticCode01&state={state}"))
        .await
        .assert_forbidden();

    assert!(connection(a).await?.is_none());
    http.assert_not_sent(|request: &Request| request.url().contains("oauth2/token"));

    Ok(())
}

#[laravel::test(app = with_ponto)]
async fn another_vereniging_never_sees_ends_or_takes_the_integration(app: Application) -> laravel::Result<()> {
    let http = ponto(
        tokens("ai name offline_access"),
        ORGANIZATION,
        vec![account(ACCOUNT, &iban(1))],
    );
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    connect(&app, a, &pen_a).await;

    let page = as_user(app.get(SETTINGS), b, &pen_b).await;
    assert_eq!(page.assert_inertia().prop("details"), Some(&Value::Null));
    as_user(app.delete(PONTO), b, &pen_b).await.assert_not_found();
    assert!(accounts(b).await?.is_empty());
    // One organisation of Ponto serves one vereniging.
    assert_eq!(outcome(&app, &connect(&app, b, &pen_b).await, b, &pen_b).await, "taken");

    assert!(connection(a).await?.is_some());
    assert!(connection(b).await?.is_none());
    http.assert_not_sent(|request: &Request| request.method() == Method::DELETE);

    Ok(())
}

// NOTE: Ponto Connect v2 API reference, "Delete Organization Integration" with a client token, and
// services, "Billing": the integration ends at Ponto, so Ponto stops billing the vereniging.
#[laravel::test(app = with_ponto)]
async fn unlinking_ends_the_integration_at_ponto(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let _http = ponto(
            tokens("ai name offline_access"),
            ORGANIZATION,
            vec![account(ACCOUNT, &iban(1))],
        );
        connect(&app, a, &pen).await;
    }

    // An outage keeps the connection, so a retry ends it.
    {
        let _http = ponto(client::failed_connection(), ORGANIZATION, vec![]);
        let back = as_user(app.delete(PONTO), a, &pen).await;
        assert_eq!(outcome(&app, &back, a, &pen).await, "unreachable");
        assert!(connection(a).await?.is_some());
    }

    let http = ponto(
        json!({ "access_token": "SyntheticClientToken01", "expires_in": 1799, "scope": "", "token_type": "bearer" }),
        ORGANIZATION,
        vec![],
    );
    as_user(app.delete(PONTO), a, &pen).await.assert_redirect_to(SETTINGS);
    http.assert_sent(|request: &Request| {
        request.url() == format!("https://{API}/oauth2/token") && request.data()["grant_type"] == "client_credentials"
    });
    http.assert_sent(|request: &Request| {
        request.method() == Method::DELETE
            && request.url() == format!("https://{API}/organizations/{ORGANIZATION}/integration")
            && request.has_header("authorization", "Bearer SyntheticClientToken01")
    });
    assert!(connection(a).await?.is_none());
    assert!(accounts(a).await?.is_empty());
    assert_eq!(actions(a, AuditAction::PontoDisconnected).await?, 1);

    Ok(())
}

// Linking another organisation ends the first integration at Ponto, so it is not billed twice.
#[laravel::test(app = with_ponto)]
async fn linking_another_organisation_ends_the_first_integration(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let _http = ponto(tokens("ai name offline_access"), ORGANIZATION, vec![]);
        connect(&app, a, &pen).await;
    }
    let http = ponto(tokens("ai name offline_access"), OTHER_ORGANIZATION, vec![]);
    assert_eq!(outcome(&app, &connect(&app, a, &pen).await, a, &pen).await, "connected");

    http.assert_sent(|request: &Request| {
        request.method() == Method::DELETE
            && request.url() == format!("https://{API}/organizations/{ORGANIZATION}/integration")
    });
    let stored = connection(a).await?.expect("a connection");
    assert_eq!(stored.organization_id.to_string(), OTHER_ORGANIZATION);

    Ok(())
}

#[laravel::test(app = without_ponto)]
async fn a_server_without_ponto_offers_no_link(app: Application) -> laravel::Result<()> {
    let http = ponto(tokens("ai name offline_access"), ORGANIZATION, vec![]);
    let (a, pen) = vereniging(&app, "A").await?;

    let page = as_user(app.get(SETTINGS), a, &pen).await;
    assert_eq!(
        page.assert_inertia()
            .prop("integration")
            .map(|integration| &integration["available"]),
        Some(&json!(false))
    );
    as_user(app.post(PONTO), a, &pen).await.assert_status(503);
    http.assert_not_sent(|request: &Request| request.url().contains("ponto"));

    Ok(())
}

// NOTE: laravel-rust 0.4 container.md: an error from a booted callback stops the application, so
// with Ponto on a missing setting or a key that does not open stops the server.
fn without_application_id() -> Application {
    configured(&certificate().key, "")
        .with_env("PONTO_APPLICATION_ID", "")
        .create()
}

fn with_wrong_passphrase() -> Application {
    configured(&certificate().encrypted_key, "not-the-passphrase").create()
}

#[laravel::test(app = without_application_id)]
#[should_panic(expected = "PONTO_APPLICATION_ID")]
async fn a_missing_ponto_setting_stops_the_server(_app: Application) {}

#[laravel::test(app = with_wrong_passphrase)]
#[should_panic(expected = "PONTO_PRIVATE_KEY_PASSPHRASE")]
async fn a_wrong_passphrase_stops_the_server(_app: Application) {}

fn with_legacy_key() -> Application {
    let key = certificate().certificate.with_file_name("legacy_key.pem");
    std::fs::write(
        &key,
        "-----BEGIN RSA PRIVATE KEY-----\nProc-Type: 4,ENCRYPTED\nDEK-Info: AES-256-CBC,00000000000000000000000000000000\n\nAAAA\n-----END RSA PRIVATE KEY-----\n",
    )
    .expect("written");
    configured(&key, PASSPHRASE).create()
}

// The Isabel sandbox issues its key in the legacy OpenSSL format; boot names the conversion.
#[laravel::test(app = with_legacy_key)]
#[should_panic(expected = "openssl pkcs8 -topk8")]
async fn a_key_in_the_legacy_format_stops_the_server_with_the_conversion(_app: Application) {}

#[laravel::test(app = with_encrypted_key)]
async fn an_encrypted_key_opens_with_its_passphrase(_app: Application) -> laravel::Result<()> {
    assert!(laravel::resolve::<app::ponto::PontoClient>().await?.enabled());

    Ok(())
}
