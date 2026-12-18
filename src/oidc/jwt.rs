// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Verifies a compact JWS (RFC 7515 section 7.1) against a JWK Set (RFC 7517) with aws-lc-rs.

use aws_lc_rs::signature::{self, RsaParameters, RsaPublicKeyComponents, UnparsedPublicKey};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Deserialize;
use serde_json::Value;

use super::{OidcError, SigningAlg};

/// A JWK Set: the issuer's public keys.
#[derive(Deserialize)]
pub(super) struct Jwks {
    keys: Vec<Jwk>,
}

/// A public key of the set, with the members OpenCash reads (RFC 7518 sections 6.2 and 6.3).
#[derive(Deserialize)]
pub(super) struct Jwk {
    kty: String,
    kid: Option<String>,
    alg: Option<String>,
    #[serde(rename = "use")]
    usage: Option<String>,
    n: Option<String>,
    e: Option<String>,
    crv: Option<String>,
    x: Option<String>,
    y: Option<String>,
}

#[derive(Deserialize)]
struct Header {
    alg: String,
    kid: Option<String>,
    crit: Option<Value>,
}

impl Jwk {
    /// Returns the one accepted algorithm this key verifies, or `None` when it has none or several.
    // NOTE: RFC 8725 section 3.1: each key is used with exactly one algorithm; a key that names its
    // `alg` uses that, a key that does not uses the one accepted algorithm of its type.
    pub(super) fn algorithm(&self, accepted: &[SigningAlg]) -> Option<SigningAlg> {
        if self.usage.as_deref().is_some_and(|usage| usage != "sig") {
            return None;
        }
        let fits = |alg: &SigningAlg| match alg {
            SigningAlg::RS256 | SigningAlg::PS256 => self.kty == "RSA",
            SigningAlg::ES256 => self.kty == "EC" && self.crv.as_deref() == Some("P-256"),
            SigningAlg::ES384 => self.kty == "EC" && self.crv.as_deref() == Some("P-384"),
        };
        if let Some(named) = &self.alg {
            return SigningAlg::parse(named).filter(|alg| accepted.contains(alg) && fits(alg));
        }
        let mut candidates = accepted.iter().filter(|alg| fits(alg));
        match (candidates.next(), candidates.next()) {
            (Some(alg), None) => Some(*alg),
            _ => None,
        }
    }

    fn verify(&self, alg: SigningAlg, message: &[u8], sig: &[u8]) -> bool {
        let decode = |value: &Option<String>| value.as_deref().and_then(|value| URL_SAFE_NO_PAD.decode(value).ok());
        match alg {
            SigningAlg::RS256 | SigningAlg::PS256 => {
                let (Some(n), Some(e)) = (decode(&self.n), decode(&self.e)) else {
                    return false;
                };
                // NOTE: RFC 7518 section 3.3 and ARCHITECTURE 4.4 (#80): an RSA key of at least 2048
                // bits, which these parameters enforce.
                let params: &RsaParameters = if alg == SigningAlg::RS256 {
                    &signature::RSA_PKCS1_2048_8192_SHA256
                } else {
                    &signature::RSA_PSS_2048_8192_SHA256
                };
                RsaPublicKeyComponents { n: &n, e: &e }
                    .verify(params, message, sig)
                    .is_ok()
            }
            SigningAlg::ES256 | SigningAlg::ES384 => {
                let (Some(x), Some(y)) = (decode(&self.x), decode(&self.y)) else {
                    return false;
                };
                let (size, verifier) = if alg == SigningAlg::ES256 {
                    (32, &signature::ECDSA_P256_SHA256_FIXED)
                } else {
                    (48, &signature::ECDSA_P384_SHA384_FIXED)
                };
                if x.len() != size || y.len() != size {
                    return false;
                }
                let point = [&[0x04][..], &x, &y].concat();
                UnparsedPublicKey::new(verifier, point).verify(message, sig).is_ok()
            }
        }
    }
}

/// Verifies the token's signature with the key its header names and returns its claims.
pub(super) fn verify(token: &str, jwks: &Jwks, accepted: &[SigningAlg]) -> Result<Value, OidcError> {
    let mut parts = token.split('.');
    let (Some(header), Some(payload), Some(sig), None) = (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(OidcError::Invalid("id_token form"));
    };
    let decoded = |part: &str| {
        URL_SAFE_NO_PAD
            .decode(part)
            .map_err(|_| OidcError::Invalid("id_token form"))
    };
    let head: Header = serde_json::from_slice(&decoded(header)?).map_err(|_| OidcError::Invalid("id_token header"))?;
    // NOTE: RFC 7515 section 4.1.11: an extension OpenCash does not understand makes the JWS invalid.
    if head.crit.is_some() {
        return Err(OidcError::Invalid("crit"));
    }
    let alg = SigningAlg::parse(&head.alg)
        .filter(|alg| accepted.contains(alg))
        .ok_or(OidcError::Invalid("alg"))?;

    let mut keys = jwks
        .keys
        .iter()
        .filter(|key| key.algorithm(accepted) == Some(alg) && (head.kid.is_none() || key.kid == head.kid));
    let key = match (keys.next(), keys.next()) {
        (Some(key), None) => key,
        _ => return Err(OidcError::Invalid("key")),
    };
    let message = &token.as_bytes()[..header.len() + 1 + payload.len()];
    if !key.verify(alg, message, &decoded(sig)?) {
        return Err(OidcError::Invalid("signature"));
    }

    serde_json::from_slice(&decoded(payload)?).map_err(|_| OidcError::Invalid("id_token claims"))
}

/// Encodes bytes as base64url without padding.
pub(super) fn base64url(bytes: impl AsRef<[u8]>) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}
