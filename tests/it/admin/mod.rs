// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The platform admin dashboard: its own host (or `/admin` locally), its sign-in through Google
//! Workspace against recorded synthetic Google answers, its roles, and its database user, which
//! reads metadata only (docs/ARCHITECTURE.md 4.1 and 4.4).

pub(crate) mod database_user;
mod decisions;
mod kvk_numbers;
mod logos;
mod notices;
mod review;
mod sign_in;
mod signups;
mod storage;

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
pub(crate) const SIGN_IN: [(&str, &str); 5] = [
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
pub(crate) struct Person {
    sub: &'static str,
    email: &'static str,
    hd: Option<&'static str>,
    verified: bool,
    groups: &'static [&'static str],
}

pub(crate) const SUPPORTER: Person = Person {
    sub: "1001",
    email: "support@openhospi.nl",
    hd: Some("openhospi.nl"),
    verified: true,
    groups: &[SUPPORT],
};
pub(crate) const BOARD_MEMBER: Person = Person {
    sub: "1002",
    email: "bestuur@openhospi.nl",
    hd: Some("openhospi.nl"),
    verified: true,
    groups: &[SUPPORT, BESTUUR],
};

/// A synthetic Google: one RSA key for its ID tokens, the JWKS that publishes it.
pub(crate) struct Google {
    // pq-exempt: a test stand-in for Google's RS256 issuer key (ARCHITECTURE 4.2, #80).
    key: KeyPair,
}

impl Google {
    pub(crate) fn new() -> Self {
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

    /// Fakes Google's token endpoint, JWKS and Cloud Identity for one sign-in with `id_token`, by a
    /// person who is a direct member of `groups`: a group's id is the part of its address before
    /// the `@`, and its membership lookup answers 200 for a member and 404 for anyone else.
    fn answer(&self, id_token: String, groups: &[&str]) -> client::HttpFake {
        let groups: Vec<String> = groups.iter().map(|group| group_id(group).to_owned()).collect();
        self.answer_groups(id_token, move |request: &client::Request| {
            let url = request.url();
            if let Some(address) = url.split("groups:lookup?groupKey.id=").nth(1) {
                let address = address.replace("%40", "@");
                return client::response().json(json!({ "name": format!("groups/{}", group_id(&address)) }));
            }
            if groups
                .iter()
                .any(|id| url.contains(&format!("/groups/{id}/memberships:lookup?")))
            {
                client::response().json(json!({ "name": "groups/x/memberships/1" }))
            } else {
                client::response().status(404).json(json!({
                    "error": { "code": 404, "message": "Membership does not exist.", "status": "NOT_FOUND" }
                }))
            }
        })
    }

    /// Fakes Google for one sign-in with `id_token`, with `groups` as Cloud Identity's answer.
    fn answer_groups(&self, id_token: String, groups: impl Into<client::FakeHandler>) -> client::HttpFake {
        client::fake()
            .with(
                "oauth2.googleapis.com/token",
                json!({ "access_token": "synthetic-access", "id_token": id_token, "token_type": "Bearer" }),
            )
            .with("www.googleapis.com/oauth2/v3/certs", self.jwks())
            .with("cloudidentity.googleapis.com/*", groups)
            .prevent_stray_requests()
    }
}

/// A synthetic Cloud Identity group id for a group address.
fn group_id(address: &str) -> &str {
    address
        .split('@')
        .next()
        .unwrap_or(address)
        .trim_start_matches("opencash-admin-")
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

pub(crate) async fn signed_in(app: &Application, google: &Google, person: &Person) -> TestResponse {
    let response = sign_in_with(app, google, LOCAL, person, |_| ()).await;
    response.assert_redirect_to("/admin");
    response
}

pub(crate) async fn audited(action: AdminAction) -> laravel::Result<Vec<AdminAuditRecord>> {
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
