// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Ponto's webhook calls: the JWT in the `Signature` header checked against the Isabel API Hub's
//! keys before anything of the call is read.

use aws_lc_rs::digest::{SHA512, digest};
use aws_lc_rs::signature::{RSA_PKCS1_2048_8192_SHA512, RsaPublicKeyComponents};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use laravel::str::Uuid;
use serde::{Deserialize, Serialize};

use super::{Document, JSON_API, PontoClient, PontoError, json};

/// The issuer of every webhook signature (Isabel API Hub webhooks, "Signature", step 4).
const ISSUER: &str = "https://api.ibanity.com";
/// How far ahead of this server's clock a signature may say it was issued.
const SKEW: i64 = 60;

/// The keys that sign webhook calls, as the API Hub lists them; safe to keep for an hour.
#[derive(Deserialize, Serialize)]
pub struct WebhookKeys {
    keys: Vec<Key>,
}

/// An RSA public key of the set (RFC 7517 section 4, RFC 7518 section 6.3.1).
#[derive(Deserialize, Serialize)]
struct Key {
    kid: String,
    kty: String,
    n: String,
    e: String,
}

/// A call whose signature holds: its event, the organisation it concerns, and the signature's id
/// and end, for the replay guard.
#[derive(Debug)]
pub struct Webhook {
    /// The event type, such as `pontoConnect.integration.accountAdded`.
    pub kind: String,
    /// The Ponto organisation the event concerns, when it names one.
    pub organization: Option<Uuid>,
    /// The signature's `jti`.
    pub id: String,
    /// The signature's `exp`, in seconds since the epoch.
    pub expires: i64,
}

#[derive(Deserialize)]
struct Header {
    alg: String,
    kid: String,
}

#[derive(Deserialize)]
struct Claims {
    aud: String,
    digest: String,
    exp: i64,
    iat: i64,
    iss: String,
    jti: String,
}

#[derive(Deserialize)]
struct Event {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    relationships: Relationships,
}

#[derive(Default, Deserialize)]
struct Relationships {
    organization: Option<Document<Related>>,
}

#[derive(Deserialize)]
struct Related {
    id: Uuid,
}

impl PontoClient {
    /// Reads the keys that sign webhook calls.
    ///
    /// # Errors
    ///
    /// Returns a [`PontoError`] when the API Hub refuses or does not answer.
    // NOTE: Isabel API Hub webhooks, "Signature", step 2, and API reference "List keys": the
    // application certificate fetches the keys, sandbox and live apart.
    pub async fn webhook_keys(&self) -> Result<WebhookKeys, PontoError> {
        let link = self.link()?;
        let request = link.api.request().accept(JSON_API).get(&link.webhook_keys);
        json(link, request, "webhook keys").await
    }

    /// Checks a webhook call's signature against `keys` and returns its event.
    ///
    /// # Errors
    ///
    /// Returns [`PontoError::Unsigned`] naming the failed check, and [`PontoError::Unreadable`]
    /// for a signed body that is no event.
    // NOTE: Isabel API Hub webhooks, "Signature", steps 1 to 4: RS512 only, the key by `kid`, then
    // `aud`, `digest`, `exp`, `iat`, `iss` and `jti` (RFC 7515 section 5.2, RFC 7519 section 7.2).
    pub fn webhook(&self, keys: &WebhookKeys, body: &[u8], signature: &str) -> Result<Webhook, PontoError> {
        let link = self.link()?;
        let mut parts = signature.split('.');
        let (Some(header), Some(payload), Some(sig), None) = (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(PontoError::Unsigned("form"));
        };
        let decode = |part: &str| URL_SAFE_NO_PAD.decode(part).map_err(|_| PontoError::Unsigned("form"));
        let head: Header = serde_json::from_slice(&decode(header)?).map_err(|_| PontoError::Unsigned("header"))?;
        if head.alg != "RS512" {
            return Err(PontoError::Unsigned("alg"));
        }
        let key = keys
            .keys
            .iter()
            .find(|key| key.kid == head.kid && key.kty == "RSA")
            .ok_or(PontoError::Unsigned("kid"))?;
        let (n, e) = (decode(&key.n)?, decode(&key.e)?);
        let message = &signature.as_bytes()[..header.len() + 1 + payload.len()];
        RsaPublicKeyComponents { n: &n, e: &e }
            .verify(&RSA_PKCS1_2048_8192_SHA512, message, &decode(sig)?)
            .map_err(|_| PontoError::Unsigned("signature"))?;

        let claims: Claims = serde_json::from_slice(&decode(payload)?).map_err(|_| PontoError::Unsigned("claims"))?;
        let now = laravel::now().timestamp().as_second();
        let failed = [
            (claims.iss != ISSUER, "iss"),
            (claims.aud != link.application_id, "aud"),
            (claims.digest != STANDARD.encode(digest(&SHA512, body)), "digest"),
            (claims.exp <= now, "exp"),
            (claims.iat > now + SKEW, "iat"),
        ];
        if let Some((_, check)) = failed.into_iter().find(|(failed, _)| *failed) {
            return Err(PontoError::Unsigned(check));
        }

        let event: Document<Event> = serde_json::from_slice(body).map_err(|_| PontoError::Unreadable("event"))?;
        Ok(Webhook {
            kind: event.data.kind,
            organization: event.data.relationships.organization.map(|related| related.data.id),
            id: claims.jti,
            expires: claims.exp,
        })
    }
}
