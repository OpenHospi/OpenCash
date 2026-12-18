// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::net::IpAddr;

use serde_json::json;

use super::fetch::is_public;
use super::jwt::Jwk;
use super::{Expected, OidcError, SigningAlg, claims_of, endpoint, issuer_url};

fn ip(address: &str) -> IpAddr {
    address.parse().expect("an address")
}

#[test]
fn refuses_every_address_that_is_not_public() {
    for address in [
        "0.0.0.0",
        "10.1.2.3",
        "100.64.0.1",
        "127.0.0.1",
        "169.254.169.254",
        "172.16.0.1",
        "172.31.255.255",
        "192.0.0.8",
        "192.0.2.1",
        "192.168.1.1",
        "198.18.0.1",
        "198.51.100.7",
        "203.0.113.9",
        "224.0.0.1",
        "255.255.255.255",
        "::",
        "::1",
        "::ffff:127.0.0.1",
        "::ffff:8.8.8.8",
        "64:ff9b::7f00:1",
        "fc00::1",
        "fd12:3456::1",
        "fe80::1",
        "ff02::1",
        "2001:db8::1",
        "2001::1",
        "2002:7f00:1::1",
    ] {
        assert!(!is_public(ip(address)), "{address} passed as public");
    }
}

#[test]
fn accepts_public_unicast_addresses() {
    for address in ["8.8.8.8", "1.1.1.1", "172.32.0.1", "2a01:4f8::1", "2606:4700::1111"] {
        assert!(is_public(ip(address)), "{address} was refused");
    }
}

#[test]
fn accepts_only_https_on_a_host_name() {
    assert!(issuer_url("https://www.example.org").is_ok());
    for refused in [
        "http://www.example.org",
        "https://127.0.0.1",
        "https://[::1]/",
        "https://user:pw@www.example.org",
        "https://www.example.org/?tenant=1",
        "https://www.example.org/#x",
        "file:///etc/passwd",
    ] {
        assert!(
            matches!(issuer_url(refused), Err(OidcError::UnsafeUrl)),
            "{refused} passed"
        );
    }
    assert!(endpoint("https://www.example.org/oauth/token?x=1").is_ok());
}

fn jwk(value: serde_json::Value) -> Jwk {
    serde_json::from_value(value).expect("a JWK")
}

#[test]
fn binds_each_key_to_exactly_one_accepted_algorithm() {
    let rsa = jwk(json!({ "kty": "RSA", "n": "AQAB", "e": "AQAB" }));
    assert_eq!(rsa.algorithm(&[SigningAlg::RS256]), Some(SigningAlg::RS256));
    // Two RSA algorithms accepted and none named: the key is ambiguous and verifies nothing.
    assert_eq!(rsa.algorithm(&[SigningAlg::RS256, SigningAlg::PS256]), None);

    let named = jwk(json!({ "kty": "RSA", "alg": "PS256", "n": "AQAB", "e": "AQAB" }));
    assert_eq!(
        named.algorithm(&[SigningAlg::RS256, SigningAlg::PS256]),
        Some(SigningAlg::PS256)
    );
    assert_eq!(named.algorithm(&[SigningAlg::RS256]), None);

    let hs = jwk(json!({ "kty": "oct", "alg": "HS256" }));
    assert_eq!(hs.algorithm(&[SigningAlg::RS256]), None);

    let encryption = jwk(json!({ "kty": "RSA", "use": "enc", "n": "AQAB", "e": "AQAB" }));
    assert_eq!(encryption.algorithm(&[SigningAlg::RS256]), None);

    let p256 = jwk(json!({ "kty": "EC", "crv": "P-256", "x": "", "y": "" }));
    assert_eq!(
        p256.algorithm(&[SigningAlg::ES256, SigningAlg::ES384]),
        Some(SigningAlg::ES256)
    );
}

const NOW: i64 = 1_800_000_000;

fn expected() -> Expected<'static> {
    Expected {
        issuer: "https://www.example.org",
        client_id: "opencash",
        nonce: "n-0S6_WzA2Mj",
        algorithms: &[SigningAlg::RS256],
        now: NOW,
        reauthenticated_after: None,
    }
}

fn claims() -> serde_json::Value {
    json!({
        "iss": "https://www.example.org",
        "sub": "1234",
        "aud": "opencash",
        "exp": NOW + 240,
        "iat": NOW,
        "nonce": "n-0S6_WzA2Mj",
        "amr": ["pwd"],
        "acr": "urn:c2id:acr:silver",
    })
}

fn refusal(change: impl FnOnce(&mut serde_json::Value)) -> &'static str {
    let mut claims = claims();
    change(&mut claims);
    match claims_of(&claims, &expected()) {
        Err(OidcError::Invalid(check)) => check,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn reads_the_claims_of_a_valid_token() {
    let token = claims_of(&claims(), &expected()).expect("valid claims");
    assert_eq!(token.subject, "1234");
    assert_eq!(token.amr, ["pwd"]);
}

// NOTE: OIDC Core 1.0 section 3.1.3.7: each claim check refuses on its own.
#[test]
fn refuses_each_wrong_claim() {
    assert_eq!(refusal(|c| c["iss"] = json!("https://evil.example.org")), "iss");
    assert_eq!(refusal(|c| c["aud"] = json!("another-client")), "aud");
    assert_eq!(refusal(|c| c["aud"] = json!(["opencash", "another-client"])), "azp");
    assert_eq!(refusal(|c| c["azp"] = json!("another-client")), "azp");
    assert_eq!(refusal(|c| c["exp"] = json!(NOW - 61)), "exp");
    assert_eq!(refusal(|c| c["iat"] = json!(NOW + 120)), "iat");
    assert_eq!(refusal(|c| c["iat"] = json!(NOW - 601)), "iat");
    assert_eq!(refusal(|c| c["nonce"] = json!("another-nonce")), "nonce");
    assert_eq!(
        refusal(|c| {
            c.as_object_mut().expect("an object").remove("nonce");
        }),
        "nonce"
    );
    assert_eq!(refusal(|c| c["sub"] = json!("")), "sub");
}

// NOTE: OIDC Core 1.0 section 3.1.2.1: after `max_age=0` the token proves a sign-in since the request.
#[test]
fn a_reauthentication_needs_an_auth_time_since_the_request() {
    let asked = Expected {
        reauthenticated_after: Some(NOW - 30),
        ..expected()
    };
    let with = |auth_time: Option<i64>| {
        let mut claims = claims();
        if let Some(auth_time) = auth_time {
            claims["auth_time"] = json!(auth_time);
        }
        claims_of(&claims, &asked)
    };
    assert!(with(Some(NOW - 10)).is_ok());
    assert!(matches!(with(None), Err(OidcError::Invalid("auth_time"))));
    assert!(matches!(with(Some(NOW - 91)), Err(OidcError::Invalid("auth_time"))));
    assert!(matches!(with(Some(NOW + 61)), Err(OidcError::Invalid("auth_time"))));
    assert!(claims_of(&claims(), &expected()).is_ok());
}

#[test]
fn counts_only_mfa_hwk_and_swk_as_more_than_one_factor() {
    let amr = |values: &[&str]| values.iter().map(|value| (*value).to_owned()).collect::<Vec<_>>();
    assert!(!super::multi_factor(&amr(&["pwd"])));
    assert!(!super::multi_factor(&amr(&["pwd", "otp"])));
    assert!(!super::multi_factor(&[]));
    assert!(super::multi_factor(&amr(&["pwd", "mfa"])));
    assert!(super::multi_factor(&amr(&["hwk"])));
    assert!(super::multi_factor(&amr(&["swk"])));
}
