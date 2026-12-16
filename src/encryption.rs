// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

//! Encrypts the fields of a vereniging under its own data key, which OpenBao Transit wraps.
//!
//! The data key is 512 bits from Transit's datakey endpoint: the first half is the AES-256-GCM
//! key, the second the HMAC-SHA-256 key of the blind indexes. Only its wrapped form is stored.
//! An unwrapped key lives for one request, command or job (`#[laravel::once]`).

use std::sync::Arc;

use aws_lc_rs::aead::{AES_256_GCM, Aad, NONCE_LEN, Nonce, RandomizedNonceKey};
use aws_lc_rs::hmac;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::db;
use laravel::errors::Status;
use laravel::http::client;
use laravel::prelude::*;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::json;

use crate::config::services::OpenBao;
use crate::models::VerenigingId;

/// The first byte of every ciphertext: AES-256-GCM under the data key, with a random 96-bit nonce.
// NOTE: NIST SP 800-38D 8.3: random 96-bit nonces stay safe up to 2^32 encryptions per key, far
// above what one vereniging writes.
const AES_256_GCM_V1: u8 = 1;

/// Why a value could not be encrypted or decrypted.
#[derive(Debug, thiserror::Error, Status)]
pub enum KeyError {
    #[error("the key service cannot be reached")]
    #[status(503)]
    Unreachable(#[from] client::Error),
    #[error("the key service refused the request with status {0}")]
    Refused(u16),
    #[error("the key service sent a reply that is no data key")]
    Malformed,
    #[error("the vereniging has no data key")]
    Missing,
    #[error("AES-256-GCM failed to seal the value")]
    Seal,
    #[error("the value does not decrypt for this vereniging and record")]
    Undecryptable,
}

struct DataKey {
    aead: RandomizedNonceKey,
    index: hmac::Key,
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

/// Creates the Transit key of a vereniging and stores its wrapped data key.
///
/// # Errors
///
/// Returns a [`KeyError`] when OpenBao fails, and the database's error.
pub async fn create_data_key(vereniging: VerenigingId) -> laravel::Result<()> {
    transit(
        &format!("keys/vereniging-{vereniging}"),
        json!({ "type": "aes256-gcm96" }),
    )
    .await?;
    let response = transit(
        &format!("datakey/wrapped/vereniging-{vereniging}"),
        json!({ "bits": 512 }),
    )
    .await?;
    let wrapped = data::<Wrapped>(&response)?.ciphertext;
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
    let key = data_key(vereniging).await?;
    let mut sealed = plaintext.to_vec();
    let nonce = key
        .aead
        .seal_in_place_append_tag(Aad::from(associated_data(vereniging, record)), &mut sealed)
        .map_err(|_| KeyError::Seal)?;

    Ok([&[AES_256_GCM_V1], nonce.as_ref().as_slice(), &sealed].concat())
}

/// Decrypts a value that [`encrypt`] made for the same vereniging and record.
///
/// # Errors
///
/// Returns [`KeyError::Undecryptable`] for a value of another vereniging or record, or a changed
/// one, and a [`KeyError`] when the data key cannot be unwrapped.
pub async fn decrypt(vereniging: VerenigingId, record: &str, ciphertext: &[u8]) -> laravel::Result<Vec<u8>> {
    let key = data_key(vereniging).await?;
    let Some((&AES_256_GCM_V1, rest)) = ciphertext.split_first() else {
        return Err(KeyError::Undecryptable.into());
    };
    let (nonce, sealed) = rest.split_at_checked(NONCE_LEN).ok_or(KeyError::Undecryptable)?;
    let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| KeyError::Undecryptable)?;
    let mut opened = sealed.to_vec();
    let length = key
        .aead
        .open_in_place(nonce, Aad::from(associated_data(vereniging, record)), &mut opened)
        .map_err(|_| KeyError::Undecryptable)?
        .len();
    opened.truncate(length);

    Ok(opened)
}

/// Returns the blind index of a value of `field` (such as `users.email`): an HMAC-SHA-256 under the
/// vereniging's index key, for an exact match on an encrypted column.
///
/// # Errors
///
/// Returns a [`KeyError`] when the data key cannot be unwrapped.
pub async fn blind_index(vereniging: VerenigingId, field: &str, value: &[u8]) -> laravel::Result<Vec<u8>> {
    let key = data_key(vereniging).await?;
    let mut context = hmac::Context::with_key(&key.index);
    context.update(field.as_bytes());
    context.update(&[0]);
    context.update(value);

    Ok(context.sign().as_ref().to_vec())
}

fn associated_data(vereniging: VerenigingId, record: &str) -> Vec<u8> {
    [&[AES_256_GCM_V1], format!("{vereniging}/{record}").as_bytes()].concat()
}

#[laravel::once]
async fn data_key(vereniging: VerenigingId) -> laravel::Result<Arc<DataKey>> {
    let wrapped = vereniging
        .scope(async || db::query!("SELECT wrapped FROM data_keys").scalar::<String>().await)
        .await?
        .ok_or(KeyError::Missing)?;
    let response = transit(
        &format!("decrypt/vereniging-{vereniging}"),
        json!({ "ciphertext": wrapped }),
    )
    .await?;
    let bytes = STANDARD
        .decode(data::<Unwrapped>(&response)?.plaintext)
        .map_err(|_| KeyError::Malformed)?;
    let (aead, index) = bytes.split_at_checked(32).ok_or(KeyError::Malformed)?;
    if index.len() != 32 {
        return Err(KeyError::Malformed.into());
    }

    Ok(Arc::new(DataKey {
        aead: RandomizedNonceKey::new(&AES_256_GCM, aead).map_err(|_| KeyError::Malformed)?,
        index: hmac::Key::new(hmac::HMAC_SHA256, index),
    }))
}

// NOTE: OpenBao 2.7 Transit API: POST /transit/keys/:name, /transit/datakey/wrapped/:name and
// /transit/decrypt/:name. The reply is never logged: a decrypt reply holds the data key.
async fn transit(path: &str, body: serde_json::Value) -> Result<client::Response, KeyError> {
    let config = laravel::config();
    let bao = config.section::<OpenBao>();
    let response = client::post(format!("{}/v1/transit/{path}", bao.address))
        .token(&bao.token)
        .timeout(5.seconds())
        .json(body)
        .await?;

    if response.successful() {
        Ok(response)
    } else {
        Err(KeyError::Refused(response.status().as_u16()))
    }
}

fn data<T: DeserializeOwned>(response: &client::Response) -> Result<T, KeyError> {
    response
        .json::<Reply<T>>()
        .map(|reply| reply.data)
        .map_err(|_| KeyError::Malformed)
}
