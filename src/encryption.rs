// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Encrypts the fields of a vereniging under its own data key, which OpenBao Transit wraps.
//!
//! The data key is 512 bits from Transit's datakey endpoint: the first half is the AES-256-GCM
//! key, the second the HMAC-SHA-256 key of the blind indexes. Only its wrapped form is stored.
//! An unwrapped key lives for one request, command or job (`#[laravel::once]`). The jobs in
//! [`rotation`] rotate the Transit key and replace the data key while the app keeps working.

use std::sync::Arc;
use std::time::Duration;

use aws_lc_rs::aead::{AES_256_GCM, Aad, NONCE_LEN, Nonce, RandomizedNonceKey};
use aws_lc_rs::hmac;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::db;
use laravel::errors::Status;
use laravel::http::client;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::json;

use crate::config::services::OpenBao;
use crate::models::VerenigingId;
use crate::outbound::{self, Answer, Unanswered};

pub mod rotation;

/// The first byte of every ciphertext: AES-256-GCM under the data key, with a random 96-bit nonce.
// NOTE: NIST SP 800-38D 8.3: random 96-bit nonces stay safe up to 2^32 encryptions per key, far
// above what one vereniging writes.
const AES_256_GCM_V1: u8 = 1;

/// The most an answer of OpenBao may hold; a Transit or token answer is under a kilobyte.
const MAX_BYTES: usize = 64 * 1024;
/// How long OpenCash waits for a whole answer of OpenBao.
const ANSWER_TIME: Duration = Duration::from_secs(5);

tokio::task_local! {
    /// Set while an admin request runs, whose Transit calls then go out with the admin token.
    static ADMIN_REQUEST: ();
}

/// Runs `request` with the admin token for every Transit call in it, whose policy opens a
/// signup's contact and refuses every key of a vereniging.
// NOTE: OWASP ASVS 5.0 13.2.2 and docs/ARCHITECTURE.md 4.1: an admin request holds no right on a
// vereniging's key. A task-local value stays in the request's own task, so a job the request
// queues runs with the app's token in the worker.
pub async fn as_admin<F: Future>(request: F) -> F::Output {
    ADMIN_REQUEST.scope((), request).await
}

/// Why a value could not be encrypted or decrypted.
#[derive(Debug, thiserror::Error, Status)]
pub enum KeyError {
    #[error("the key service cannot be reached")]
    #[status(503)]
    Unreachable(#[from] Unanswered),
    #[error("the key service refused the request with status {0}")]
    Refused(u16),
    #[error("the key service sent a reply that is no data key")]
    Malformed,
    #[error("the vereniging has no data key")]
    Missing,
    #[error("OPENBAO_DELETION_TOKEN is not set, and only that token deletes a key")]
    NoDeletionToken,
    #[error("AES-256-GCM failed to seal the value")]
    Seal,
    #[error("the value does not decrypt for this vereniging and record")]
    Undecryptable,
}

/// One unwrapped data key.
struct DataKey {
    aead: RandomizedNonceKey,
    index: hmac::Key,
}

/// The data keys of a vereniging: the current one, and the one it replaces while a replacement
/// runs (`rotation::ReplaceDataKey`).
struct Keys {
    current: DataKey,
    retiring: Option<DataKey>,
}

#[derive(db::FromRow)]
struct StoredKeys {
    wrapped: String,
    retiring: Option<String>,
    retiring_since: Option<Timestamp>,
}

#[derive(Deserialize)]
struct Reply<T> {
    data: T,
}

#[derive(Deserialize)]
struct Wrapped {
    ciphertext: String,
}

#[derive(Deserialize)]
struct Unwrapped {
    plaintext: String,
}

/// Creates the Transit key of a vereniging, before anything of it is stored.
///
/// # Errors
///
/// Returns a [`KeyError`] when OpenBao fails.
pub async fn create_key(vereniging: VerenigingId) -> laravel::Result<()> {
    transit(
        &format!("keys/vereniging-{vereniging}"),
        json!({ "type": "aes256-gcm96" }),
    )
    .await?;

    Ok(())
}

/// Stores a new data key of a vereniging, wrapped by its Transit key.
///
/// # Errors
///
/// Returns a [`KeyError`] when OpenBao fails, and the database's error.
pub async fn store_data_key(vereniging: VerenigingId) -> laravel::Result<()> {
    let wrapped = new_data_key(vereniging).await?;
    db::query!("INSERT INTO data_keys (vereniging_id, wrapped) VALUES ({vereniging}, {wrapped})")
        .insert()
        .await
        .map(drop)
}

/// Encrypts a value of `record` (such as `users/42/email`) for a vereniging.
///
/// The vereniging and the record are bound as associated data, so the ciphertext decrypts nowhere
/// else.
///
/// # Errors
///
/// Returns a [`KeyError`] when the data key cannot be unwrapped.
pub async fn encrypt(vereniging: VerenigingId, record: &str, plaintext: &[u8]) -> laravel::Result<Vec<u8>> {
    Ok(keys(vereniging).await?.current.seal(vereniging, record, plaintext)?)
}

/// Decrypts a value that [`encrypt`] made for the same vereniging and record, under the current data
/// key or, while a replacement runs, the one it replaces.
///
/// # Errors
///
/// Returns [`KeyError::Undecryptable`] for a value of another vereniging or record, or a changed
/// one, and a [`KeyError`] when the data key cannot be unwrapped.
pub async fn decrypt(vereniging: VerenigingId, record: &str, ciphertext: &[u8]) -> laravel::Result<Vec<u8>> {
    Ok(keys(vereniging).await?.open(vereniging, record, ciphertext)?)
}

/// Decrypts a text value that [`encrypt`] made for the same vereniging and record.
///
/// # Errors
///
/// Returns [`KeyError::Undecryptable`] when the value does not decrypt or is no UTF-8, and a
/// [`KeyError`] when the data key cannot be unwrapped.
pub async fn decrypt_text(vereniging: VerenigingId, record: &str, ciphertext: &[u8]) -> laravel::Result<String> {
    String::from_utf8(decrypt(vereniging, record, ciphertext).await?).map_err(|_| KeyError::Undecryptable.into())
}

/// Names a column of a row as the associated data of its ciphertext: `<table>/<id>/<column>`.
pub fn record(table: &str, id: impl std::fmt::Display, column: &str) -> String {
    format!("{table}/{id}/{column}")
}

/// Returns the blind index of a value of `field` (such as `users.email`): an HMAC-SHA-256 under the
/// vereniging's index key, for an exact match on an encrypted column.
///
/// # Errors
///
/// Returns a [`KeyError`] when the data key cannot be unwrapped.
pub async fn blind_index(vereniging: VerenigingId, field: &str, value: &[u8]) -> laravel::Result<Vec<u8>> {
    Ok(keys(vereniging).await?.current.index(field, value))
}

/// The Transit key of the restore test's canary document, which no vereniging uses; it is also the
/// owner the canary's associated data names.
pub const CANARY_KEY: &str = "restore-canary-document";

#[derive(Deserialize)]
struct NewDataKey {
    plaintext: String,
    ciphertext: String,
}

/// Seals the restore test's canary document as a vereniging's document is sealed, under a new data
/// key of [`CANARY_KEY`], and returns it with the wrapped data key. The app never unwraps that key
/// again; only the backup token does, in the restore test.
///
/// # Errors
///
/// Returns a [`KeyError`] when OpenBao fails.
// NOTE: OpenBao 2.7 Transit API: POST /transit/keys/:name, then /transit/datakey/plaintext/:name,
// which answers the data key and its wrapped form once.
pub async fn seal_canary(record: &str, plaintext: &[u8]) -> laravel::Result<(Vec<u8>, String)> {
    transit(&format!("keys/{CANARY_KEY}"), json!({ "type": "aes256-gcm96" })).await?;
    let response = transit(&format!("datakey/plaintext/{CANARY_KEY}"), json!({ "bits": 512 })).await?;
    let key = data::<NewDataKey>(&response)?;
    let sealed = DataKey::from_base64(&key.plaintext)?.seal(CANARY_KEY, record, plaintext)?;

    Ok((sealed, key.ciphertext))
}

/// The Transit key whose HMAC indexes every e-mail address across the verenigingen.
const SIGN_IN_KEY: &str = "sign-in-lookup";

#[derive(Deserialize)]
struct Hmac {
    hmac: String,
}

/// Returns the platform-wide blind index of an e-mail address: the HMAC-SHA-256 of the address in
/// lower case under OpenBao's own `sign-in-lookup` key, which never leaves OpenBao. It lets the
/// sign-in screen find the verenigingen of an address before it knows one.
///
/// # Errors
///
/// Returns a [`KeyError`] when OpenBao fails or answers with another key version than the first.
// NOTE: OpenBao 2.7 Transit API: POST /transit/hmac/:name answers `vault:v<version>:<base64>`; the key
// is never rotated, as a new version would index every address anew (ARCHITECTURE 4.4).
pub async fn sign_in_index(email: &str) -> laravel::Result<Vec<u8>> {
    let body = json!({ "input": STANDARD.encode(email.to_lowercase()) });
    let path = format!("hmac/{SIGN_IN_KEY}");
    let response = match transit(&path, body.clone()).await {
        Err(KeyError::Refused(400)) => {
            transit(&format!("keys/{SIGN_IN_KEY}"), json!({ "type": "aes256-gcm96" })).await?;
            transit(&path, body).await?
        }
        answer => answer?,
    };
    let hmac = data::<Hmac>(&response)?.hmac;
    let encoded = hmac.strip_prefix("vault:v1:").ok_or(KeyError::Malformed)?;

    Ok(STANDARD.decode(encoded).map_err(|_| KeyError::Malformed)?)
}

/// The Transit key that seals the contact of a signup for the review; it never leaves OpenBao.
const SIGNUP_CONTACTS_KEY: &str = "signup-contacts";

/// Seals the contact of a signup under OpenBao's platform key `signup-contacts`, which the app and
/// the admin dashboard use and no vereniging's key touches (owner, 2026-12-21, #1394). Returns
/// Transit's ciphertext, whose `vault:v<version>:` prefix names the key version.
///
/// # Errors
///
/// Returns a [`KeyError`] when OpenBao fails.
// NOTE: OpenBao 2.7 Transit API: POST /transit/keys/:name makes the key once and leaves an existing
// one as it is; POST /transit/encrypt/:name seals with AES-256-GCM under the newest version.
pub async fn seal_signup_contact(plaintext: &[u8]) -> laravel::Result<String> {
    transit(
        &format!("keys/{SIGNUP_CONTACTS_KEY}"),
        json!({ "type": "aes256-gcm96" }),
    )
    .await?;
    let body = json!({ "plaintext": STANDARD.encode(plaintext) });
    let response = transit(&format!("encrypt/{SIGNUP_CONTACTS_KEY}"), body).await?;

    Ok(data::<Wrapped>(&response)?.ciphertext)
}

/// Opens a contact [`seal_signup_contact`] sealed.
///
/// # Errors
///
/// Returns a [`KeyError`] when OpenBao fails or refuses the ciphertext.
pub async fn open_signup_contact(ciphertext: &str) -> laravel::Result<Vec<u8>> {
    let body = json!({ "ciphertext": ciphertext });
    let response = transit(&format!("decrypt/{SIGNUP_CONTACTS_KEY}"), body).await?;
    let plaintext = data::<Unwrapped>(&response)?.plaintext;

    Ok(STANDARD.decode(plaintext).map_err(|_| KeyError::Malformed)?)
}

/// Moves a value to the vereniging's current data key: returns it sealed again when only the
/// retiring key opens it, and `None` when the current key already does.
///
/// # Errors
///
/// Returns [`KeyError::Undecryptable`] for a value neither key opens, and a [`KeyError`] when a
/// data key cannot be unwrapped.
pub(crate) async fn reseal(
    vereniging: VerenigingId,
    record: &str,
    ciphertext: &[u8],
) -> laravel::Result<Option<Vec<u8>>> {
    let keys = keys(vereniging).await?;
    if keys.current.open(vereniging, record, ciphertext).is_ok() {
        return Ok(None);
    }
    let retiring = keys.retiring.as_ref().ok_or(KeyError::Undecryptable)?;
    let plaintext = retiring.open(vereniging, record, ciphertext)?;

    Ok(Some(keys.current.seal(vereniging, record, &plaintext)?))
}

/// Returns the blind index of a value under the data key a replacement retires, while one runs, so
/// a uniqueness check also sees rows not yet reindexed.
///
/// # Errors
///
/// Returns a [`KeyError`] when a data key cannot be unwrapped.
pub async fn retiring_blind_index(
    vereniging: VerenigingId,
    field: &str,
    value: &[u8],
) -> laravel::Result<Option<Vec<u8>>> {
    Ok(keys(vereniging)
        .await?
        .retiring
        .as_ref()
        .map(|retiring| retiring.index(field, value)))
}

/// Binds the format byte, the owner (a vereniging, or [`CANARY_KEY`]) and the record.
fn associated_data(owner: impl std::fmt::Display, record: &str) -> Vec<u8> {
    [&[AES_256_GCM_V1], format!("{owner}/{record}").as_bytes()].concat()
}

/// Asks Transit for a new 512-bit data key, wrapped by the vereniging's key.
async fn new_data_key(vereniging: VerenigingId) -> Result<String, KeyError> {
    let response = transit(
        &format!("datakey/wrapped/vereniging-{vereniging}"),
        json!({ "bits": 512 }),
    )
    .await?;

    Ok(data::<Wrapped>(&response)?.ciphertext)
}

impl Keys {
    /// Opens a value under the current key or, while a replacement runs, the retiring one.
    fn open(&self, vereniging: VerenigingId, record: &str, ciphertext: &[u8]) -> Result<Vec<u8>, KeyError> {
        match (self.current.open(vereniging, record, ciphertext), &self.retiring) {
            (Err(KeyError::Undecryptable), Some(retiring)) => retiring.open(vereniging, record, ciphertext),
            (opened, _) => opened,
        }
    }
}

impl DataKey {
    /// Reads a 512-bit data key as Transit answers it: the AES-256-GCM key, then the HMAC key.
    fn from_base64(plaintext: &str) -> Result<Self, KeyError> {
        let bytes = STANDARD.decode(plaintext).map_err(|_| KeyError::Malformed)?;
        let (aead, index) = bytes.split_at_checked(32).ok_or(KeyError::Malformed)?;
        if index.len() != 32 {
            return Err(KeyError::Malformed);
        }

        Ok(Self {
            aead: RandomizedNonceKey::new(&AES_256_GCM, aead).map_err(|_| KeyError::Malformed)?,
            index: hmac::Key::new(hmac::HMAC_SHA256, index),
        })
    }

    fn seal(&self, owner: impl std::fmt::Display, record: &str, plaintext: &[u8]) -> Result<Vec<u8>, KeyError> {
        let mut sealed = plaintext.to_vec();
        let nonce = self
            .aead
            .seal_in_place_append_tag(Aad::from(associated_data(owner, record)), &mut sealed)
            .map_err(|_| KeyError::Seal)?;

        Ok([&[AES_256_GCM_V1], nonce.as_ref().as_slice(), &sealed].concat())
    }

    fn open(&self, vereniging: VerenigingId, record: &str, ciphertext: &[u8]) -> Result<Vec<u8>, KeyError> {
        let Some((&AES_256_GCM_V1, rest)) = ciphertext.split_first() else {
            return Err(KeyError::Undecryptable);
        };
        let (nonce, sealed) = rest.split_at_checked(NONCE_LEN).ok_or(KeyError::Undecryptable)?;
        let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| KeyError::Undecryptable)?;
        let mut opened = sealed.to_vec();
        let length = self
            .aead
            .open_in_place(nonce, Aad::from(associated_data(vereniging, record)), &mut opened)
            .map_err(|_| KeyError::Undecryptable)?
            .len();
        opened.truncate(length);

        Ok(opened)
    }

    fn index(&self, field: &str, value: &[u8]) -> Vec<u8> {
        let mut context = hmac::Context::with_key(&self.index);
        context.update(field.as_bytes());
        context.update(&[0]);
        context.update(value);

        context.sign().as_ref().to_vec()
    }
}

#[laravel::once]
async fn keys(vereniging: VerenigingId) -> laravel::Result<Arc<Keys>> {
    let stored = vereniging
        .scope(async || {
            db::query!("SELECT wrapped, retiring, retiring_since FROM data_keys WHERE vereniging_id = {vereniging}")
                .select_one_as::<StoredKeys>()
                .await
        })
        .await?
        .ok_or(KeyError::Missing)?;
    let retiring = match &stored.retiring {
        Some(wrapped) => Some(unwrap(vereniging, wrapped).await?),
        None => None,
    };

    Ok(Arc::new(Keys {
        current: unwrap(vereniging, &stored.wrapped).await?,
        retiring,
    }))
}

async fn unwrap(vereniging: VerenigingId, wrapped: &str) -> Result<DataKey, KeyError> {
    let response = transit(
        &format!("decrypt/vereniging-{vereniging}"),
        json!({ "ciphertext": wrapped }),
    )
    .await?;
    DataKey::from_base64(&data::<Unwrapped>(&response)?.plaintext)
}

/// Destroys the Transit key of a vereniging. Without the key its wrapped data key, and so every
/// field and document of the vereniging, stays closed. A key already gone is no error, so the
/// deletion runs again after a restored backup.
///
/// # Errors
///
/// Returns [`KeyError::NoDeletionToken`] without the deletion token, [`KeyError::Refused`] when
/// OpenBao refuses, and [`KeyError::Unreachable`] when it cannot be reached.
// NOTE: OpenBao 2.7 Transit API: POST /transit/keys/:name/config with deletion_allowed, then
// DELETE /transit/keys/:name. The policy compares parameters as strings, so "true" is a string.
// Only the deletion token's policy (opencash-key-delete.hcl) allows either; ASVS 5.0 13.3.2.
pub async fn delete_key(vereniging: VerenigingId) -> laravel::Result<()> {
    let config = laravel::config();
    let bao = config.section::<OpenBao>();
    let token = bao.deletion_token.as_deref().ok_or(KeyError::NoDeletionToken)?;
    let key = format!("{}/v1/transit/keys/vereniging-{vereniging}", bao.address);
    let allowed = outbound::read(
        client::post(format!("{key}/config"))
            .token(token)
            .json(json!({ "deletion_allowed": "true" })),
        MAX_BYTES,
        ANSWER_TIME,
    )
    .await
    .map_err(KeyError::from)?;
    if !allowed.successful() && allowed.text().contains("no existing key") {
        return Ok(());
    }
    if !allowed.successful() {
        return Err(KeyError::Refused(allowed.status.as_u16()).into());
    }
    let deleted = outbound::read(client::delete(key).token(token), MAX_BYTES, ANSWER_TIME)
        .await
        .map_err(KeyError::from)?;

    if deleted.successful() {
        Ok(())
    } else {
        Err(KeyError::Refused(deleted.status.as_u16()).into())
    }
}

/// Returns whether OpenBao still holds the Transit key of a vereniging.
///
/// # Errors
///
/// Returns [`KeyError::Refused`] when OpenBao answers neither the key nor its absence, and
/// [`KeyError::Unreachable`] when it cannot be reached.
// NOTE: OpenBao 2.7 Transit API, "Read key": GET /transit/keys/:name answers the key's type and the
// creation time of each version, never the key material; a missing key answers 404.
pub async fn key_exists(vereniging: VerenigingId) -> laravel::Result<bool> {
    let config = laravel::config();
    let bao = config.section::<OpenBao>();
    let key = format!("{}/v1/transit/keys/vereniging-{vereniging}", bao.address);
    let response = outbound::read(client::get(key).token(&bao.token), MAX_BYTES, ANSWER_TIME)
        .await
        .map_err(KeyError::from)?;

    match response.status {
        StatusCode::OK => Ok(true),
        StatusCode::NOT_FOUND => Ok(false),
        status => Err(KeyError::Refused(status.as_u16()).into()),
    }
}

/// Renews a periodic OpenBao token at `address`, which expires once a whole period passes without a
/// renewal.
///
/// # Errors
///
/// Returns [`KeyError::Refused`] when OpenBao refuses the renewal, and [`KeyError::Unreachable`]
/// when it cannot be reached.
// NOTE: OpenBao 2.7 Token auth API, POST /auth/token/renew-self: each renewal resets a periodic
// token's TTL to its period.
pub async fn renew_token(address: &str, token: &str) -> laravel::Result<()> {
    let response = outbound::read(
        client::post(format!("{address}/v1/auth/token/renew-self")).token(token),
        MAX_BYTES,
        ANSWER_TIME,
    )
    .await
    .map_err(KeyError::from)?;

    if response.successful() {
        Ok(())
    } else {
        Err(KeyError::Refused(response.status.as_u16()).into())
    }
}

// NOTE: OpenBao 2.7 Transit API: POST /transit/keys/:name, /transit/keys/:name/rotate,
// /transit/datakey/wrapped/:name, /transit/decrypt/:name and /transit/rewrap/:name. The reply is
// never logged: a decrypt reply holds the data key.
async fn transit(path: &str, body: serde_json::Value) -> Result<Answer, KeyError> {
    let config = laravel::config();
    let bao = config.section::<OpenBao>();
    let token = if ADMIN_REQUEST.try_with(|()| ()).is_ok() {
        &bao.admin_token
    } else {
        &bao.token
    };
    let request = client::post(format!("{}/v1/transit/{path}", bao.address))
        .token(token)
        .json(body);
    let response = outbound::read(request, MAX_BYTES, ANSWER_TIME).await?;

    if response.successful() {
        Ok(response)
    } else {
        Err(KeyError::Refused(response.status.as_u16()))
    }
}

fn data<T: DeserializeOwned>(response: &Answer) -> Result<T, KeyError> {
    response
        .json::<Reply<T>>()
        .map(|reply| reply.data)
        .map_err(|_| KeyError::Malformed)
}
