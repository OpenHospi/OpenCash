// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Ponto's webhook calls, which only start a vereniging's read sooner: signed by a synthetic key
//! the faked API Hub lists, shaped as the Isabel API Hub webhooks examples. A forged, altered,
//! expired or replayed call queues nothing, and a call for one organisation reads no other.

use app::models::{PontoRead, VerenigingId};
use aws_lc_rs::digest::{SHA512, digest};
use aws_lc_rs::rand::SystemRandom;
// pq-exempt: a test API Hub signs with RS512, the only algorithm Ponto's webhooks use (Isabel API Hub webhooks, "Signature"; ARCHITECTURE 5.2).
use aws_lc_rs::rsa::KeySize;
// pq-exempt: as above.
use aws_lc_rs::signature::{KeyPair, RSA_PKCS1_SHA256, RSA_PKCS1_SHA512, RsaEncoding, RsaKeyPair};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use laravel::http::client;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::bank_import::{iban, register};
use crate::issuer_sign_in::components;
use crate::ponto::{
    ACCOUNT, APPLICATION_ID, ORGANIZATION, OTHER_ORGANIZATION, account, connect, ponto, ponto_after, tokens, with_ponto,
};
use crate::verenigingen::vereniging;

const PATH: &str = "/api/webhooks/ponto";
const SCOPES: &str = "ai name offline_access";
const KID: &str = "synthetic_key_1";

/// The API Hub's webhook key, made for the test.
struct Hub {
    key: RsaKeyPair,
}

impl Hub {
    fn new() -> Self {
        Self {
            key: RsaKeyPair::generate(KeySize::Rsa2048).expect("an RSA key"),
        }
    }

    /// Fakes the keys endpoint after Ponto's routes.
    fn fake(&self) -> client::HttpFake {
        let (n, e) = components(self.key.public_key().as_ref());
        let keys = json!({ "keys": [{
            "alg": "RS512", "kty": "RSA", "use": "sig", "status": "ACTIVE", "kid": KID,
            "n": URL_SAFE_NO_PAD.encode(n), "e": URL_SAFE_NO_PAD.encode(e),
        }]});
        ponto_after(
            client::fake().with("api.ponto.example.test/webhooks/keys", keys),
            tokens(SCOPES),
            ORGANIZATION,
            vec![],
        )
    }

    /// Signs `claims` under the header `header` with `encoding`.
    fn sign_with(&self, header: &Value, claims: &Value, encoding: &'static dyn RsaEncoding) -> String {
        let encode = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
        let message = format!("{}.{}", encode(header), encode(claims));
        let mut signature = vec![0; self.key.public_modulus_len()];
        self.key
            .sign(encoding, &SystemRandom::new(), message.as_bytes(), &mut signature)
            .expect("a signature");
        format!("{message}.{}", URL_SAFE_NO_PAD.encode(signature))
    }

    /// Signs `body` as the API Hub does, with `change` applied to the claims first.
    fn sign(&self, body: &str, change: impl FnOnce(&mut Value)) -> String {
        let now = laravel::now().timestamp().as_second();
        let mut claims = json!({
            "aud": APPLICATION_ID,
            "digest": STANDARD.encode(digest(&SHA512, body.as_bytes())),
            "exp": now + 60,
            "iat": now,
            "iss": "https://api.ibanity.com",
            "jti": format!("00000000-0000-4000-8000-{:012}", now % 1_000_000),
        });
        change(&mut claims);
        self.sign_with(&json!({ "alg": "RS512", "kid": KID }), &claims, &RSA_PKCS1_SHA512)
    }
}

/// An event of `kind` for `organization`, as the API reference's "Integration Account Added".
fn event(kind: &str, organization: &str) -> String {
    json!({ "data": {
        "attributes": { "createdAt": "2027-01-04T09:00:00.000Z" },
        "id": "00000000-0000-4000-8000-0000000e0e01",
        "relationships": {
            "account": { "data": { "id": ACCOUNT, "type": "account" } },
            "organization": { "data": { "id": organization, "type": "organization" } },
        },
        "type": kind,
    } })
    .to_string()
}

async fn call(app: &Application, signature: Option<&str>, body: &str) -> TestResponse {
    let request = app
        .post(PATH)
        .header("content-type", "application/vnd.api+json")
        .body(body.to_owned());
    match signature {
        Some(signature) => request.header("signature", signature).await,
        None => request.await,
    }
}

/// Links `organization` for a new vereniging `name`.
async fn linked(app: &Application, name: &str, organization: &str) -> laravel::Result<VerenigingId> {
    let (id, pen) = vereniging(app, name).await?;
    register(app, id, &pen, 1).await.assert_redirect();
    let _http = ponto(tokens(SCOPES), organization, vec![account(ACCOUNT, &iban(1))]);
    connect(app, id, &pen).await;
    Ok(id)
}

fn read_for(queue: &queue::QueueFake) -> Vec<VerenigingId> {
    queue
        .pushed::<PontoRead>()
        .iter()
        .map(|pushed| pushed.job().vereniging)
        .collect()
}

// NOTE: Isabel API Hub webhooks, "Signature", and the Ponto Connect events
// `pontoConnect.integration.accountAdded` and `pontoConnect.account.transactionsCreated`.
#[laravel::test(app = with_ponto)]
async fn a_signed_call_queues_a_read_of_its_organisations_vereniging_once(app: Application) -> laravel::Result<()> {
    let a = linked(&app, "A", ORGANIZATION).await?;
    linked(&app, "B", OTHER_ORGANIZATION).await?;
    let hub = Hub::new();
    let _http = hub.fake();
    let queue = queue::fake();

    let body = event("pontoConnect.integration.accountAdded", ORGANIZATION);
    let signature = hub.sign(&body, |_| {});
    call(&app, Some(&signature), &body).await.assert_ok();
    assert_eq!(read_for(&queue), [a]);
    assert!(queue.pushed::<PontoRead>()[0].job().customer_ip.is_none());

    // The same signed call again is a replay.
    call(&app, Some(&signature), &body).await.assert_ok();
    assert_eq!(read_for(&queue), [a]);

    Ok(())
}

#[laravel::test(app = with_ponto)]
async fn a_call_that_fails_a_check_of_its_signature_is_refused(app: Application) -> laravel::Result<()> {
    linked(&app, "A", ORGANIZATION).await?;
    let hub = Hub::new();
    let _http = hub.fake();
    let queue = queue::fake();
    let body = event("pontoConnect.account.transactionsCreated", ORGANIZATION);
    let now = laravel::now().timestamp().as_second();

    call(&app, None, &body).await.assert_unauthorized();
    let claim = |name: &'static str, value: Value| hub.sign(&body, move |claims| claims[name] = value);
    for signature in [
        claim("aud", json!("00000000-0000-4000-8000-0000000a9999")),
        claim("iss", json!("https://api.ibanity.example.test")),
        claim("digest", json!(STANDARD.encode(digest(&SHA512, b"{}")))),
        claim("exp", json!(now - 1)),
        claim("iat", json!(now + 600)),
        "not.a.jwt".to_owned(),
    ] {
        call(&app, Some(&signature), &body).await.assert_unauthorized();
    }
    // RS256 in the header is a downgrade, a key the hub does not list is no key, and another key
    // signs nothing.
    let claims = json!({
        "aud": APPLICATION_ID, "digest": STANDARD.encode(digest(&SHA512, body.as_bytes())),
        "exp": now + 60, "iat": now, "iss": "https://api.ibanity.com", "jti": "00000000-0000-4000-8000-00000000f001",
    });
    for signature in [
        hub.sign_with(&json!({ "alg": "RS256", "kid": KID }), &claims, &RSA_PKCS1_SHA256),
        hub.sign_with(
            &json!({ "alg": "RS512", "kid": "synthetic_key_2" }),
            &claims,
            &RSA_PKCS1_SHA512,
        ),
        Hub::new().sign_with(&json!({ "alg": "RS512", "kid": KID }), &claims, &RSA_PKCS1_SHA512),
    ] {
        call(&app, Some(&signature), &body).await.assert_unauthorized();
    }
    // A signed body changed afterwards fails its digest.
    let signature = hub.sign(&body, |_| {});
    call(
        &app,
        Some(&signature),
        &body.replace("transactionsCreated", "transactionsUpdated"),
    )
    .await
    .assert_unauthorized();
    assert!(queue.pushed::<PontoRead>().is_empty());

    Ok(())
}

#[laravel::test(app = with_ponto)]
async fn a_call_for_no_linked_organisation_or_outside_ponto_connect_reads_nothing(
    app: Application,
) -> laravel::Result<()> {
    linked(&app, "A", ORGANIZATION).await?;
    let hub = Hub::new();
    let _http = hub.fake();
    let queue = queue::fake();

    for (n, body) in [
        event(
            "pontoConnect.integration.accountAdded",
            "00000000-0000-4000-8000-000000000c03",
        ),
        event("xs2a.account.transactionsCreated", ORGANIZATION),
    ]
    .iter()
    .enumerate()
    {
        let signature = hub.sign(body, |claims| {
            claims["jti"] = json!(format!("00000000-0000-4000-8000-00000000d{n:03}"));
        });
        call(&app, Some(&signature), body).await.assert_ok();
    }
    assert!(queue.pushed::<PontoRead>().is_empty());

    Ok(())
}
