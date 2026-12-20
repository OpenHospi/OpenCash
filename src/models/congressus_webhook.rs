// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The webhooks OpenCash registers in a vereniging's Congressus administration, whose signed calls
//! only start the role watch sooner (#56). The watch reads Congressus itself, so a missed,
//! repeated or forged call costs time at most.

use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::db;
use laravel::errors::Status;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::url;

use crate::congressus::Congressus;
use crate::congressus::webhooks::{self, SIGNALS};
use crate::encryption;
use crate::models::{CongressusMemberChange, CongressusMemberSync, CongressusRoleWatch, VerenigingId, today};

/// Why a webhook could not be registered.
#[derive(Debug, thiserror::Error, Status)]
pub enum WebhookError {
    /// Congressus created the webhook without a signing secret.
    #[error("Congressus created the webhook without a signing secret")]
    #[status(502)]
    Unsigned,
    /// The system gave no random bytes for the URL token.
    #[error("no random URL token could be drawn")]
    #[status(500)]
    Random,
}

/// A webhook of one signal, called at a URL with its own random token.
#[model(table = "congressus_webhooks")]
pub struct CongressusWebhook {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub signal: String,
    /// The SHA-256 of the token in the URL.
    pub token_hash: Vec<u8>,
    /// The webhook's id in Congressus; none while its registration runs.
    #[default]
    pub congressus_id: Option<i64>,
    /// Encrypted as record `congressus_webhooks/<id>/signing_secret`.
    #[default]
    pub signing_secret: Option<Vec<u8>>,
    #[default]
    pub created_at: Timestamp,
}

impl CongressusWebhook {
    /// Registers a webhook for each signal `vereniging` has none for yet.
    ///
    /// # Errors
    ///
    /// Returns a [`crate::congressus::CongressusError`] when Congressus refuses or does not answer,
    /// a [`crate::encryption::KeyError`] and the database's error.
    pub async fn register(vereniging: VerenigingId, congressus: &Congressus) -> laravel::Result<()> {
        for signal in SIGNALS {
            let found = vereniging
                .scope(async || {
                    Self::query()
                        .filter(Self::vereniging_id.eq(vereniging) & Self::signal.eq(signal))
                        .first()
                        .await
                })
                .await?;
            if found.as_ref().is_some_and(|webhook| webhook.congressus_id.is_some()) {
                continue;
            }
            // NOTE: Congressus API v30, "Webhooks": Congressus checks the URL with a call before it
            // answers, so the token is committed first and the check finds a waiting row.
            let token = token()?;
            let pending = vereniging
                .scope(async || {
                    if let Some(stale) = found {
                        stale.delete().await?;
                    }
                    create!(CongressusWebhook {
                        vereniging_id: vereniging,
                        signal: signal.to_owned(),
                        token_hash: hash(&token),
                    })
                    .await
                })
                .await?;
            // NOTE: the path of the `congressus_webhooks::store` route in src/routes/api.rs; the
            // webhook tests post to the registered URL, so a moved route fails them.
            let url = url::to(&format!("/api/webhooks/congressus/{token}"));
            let created = match congressus.create_webhook(&url, signal).await {
                Ok(created) => created,
                Err(error) => {
                    vereniging.scope(async || pending.delete().await).await?;
                    return Err(error.into());
                }
            };
            let Some(secret) = created.signing_secret.filter(|secret| !secret.is_empty()) else {
                // NOTE: Congressus API v30, "Verifying signatures": an unsigned webhook cannot be
                // told from a forged call, so it is removed again.
                congressus.delete_webhook(created.id).await?;
                vereniging.scope(async || pending.delete().await).await?;
                return Err(WebhookError::Unsigned.into());
            };
            vereniging
                .scope(async || {
                    let mut pending = pending;
                    let sealed = encryption::encrypt(
                        vereniging,
                        &encryption::record("congressus_webhooks", pending.id, "signing_secret"),
                        secret.as_bytes(),
                    )
                    .await?;
                    update!(pending {
                        congressus_id: Some(created.id),
                        signing_secret: Some(sealed),
                    })
                    .await
                    .map(drop)
                })
                .await?;
        }

        Ok(())
    }

    /// Deletes every webhook of `vereniging`, and asks Congressus to delete it there too.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: Congressus API v30, "Webhooks": a call to a token OpenCash no longer knows gets a
    // `401`, so a webhook Congressus could not delete only fails its calls; removing the key
    // never waits on Congressus.
    pub async fn unregister(vereniging: VerenigingId, congressus: &Congressus) -> laravel::Result<()> {
        let all = Self::query().filter(Self::vereniging_id.eq(vereniging)).get().await?;
        for webhook in all {
            if let Some(id) = webhook.congressus_id
                && let Err(error) = congressus.delete_webhook(id).await
            {
                tracing::warn!(vereniging = %vereniging, webhook = webhook.id, error = %error, "a Congressus webhook could not be deleted");
            }
            webhook.delete().await?;
        }

        Ok(())
    }

    /// Checks a call at the URL of `token` against its webhook's signing secret and queues the role
    /// watch, or the read of the members it names, of its vereniging, by the webhook's signal. A
    /// webhook whose registration runs answers without acting.
    ///
    /// # Errors
    ///
    /// Returns a `401` for an unknown token, a missing or wrong signature or a timestamp more than
    /// five minutes off; a [`crate::encryption::KeyError`], the database's and the queue's error.
    pub async fn heard(
        token: &str,
        timestamp: Option<&str>,
        signature: Option<&str>,
        body: &[u8],
    ) -> laravel::Result<()> {
        let today = today()?;
        let token_hash = hash(token);
        let vereniging = db::query!("SELECT congressus_webhook_vereniging({token_hash}, {today})")
            .select_as::<VerenigingId>()
            .await?
            .into_iter()
            .next()
            .or_abort(401)?;
        let (signal, secret) = vereniging
            .scope(async || {
                let found = Self::query()
                    .filter(Self::vereniging_id.eq(vereniging) & Self::token_hash.eq(token_hash))
                    .first()
                    .await?
                    .or_abort(401)?;
                let secret = match found.signing_secret {
                    Some(sealed) => Some(
                        encryption::decrypt(
                            vereniging,
                            &encryption::record("congressus_webhooks", found.id, "signing_secret"),
                            &sealed,
                        )
                        .await?,
                    ),
                    None => None,
                };
                Ok((found.signal, secret))
            })
            .await?;
        let Some(secret) = secret else {
            return Ok(());
        };
        let now = laravel::now().timestamp().as_second();
        webhooks::signed(&secret, timestamp.or_abort(401)?, signature.or_abort(401)?, body, now)
            .then_some(())
            .or_abort(401)?;

        // NOTE: Congressus API v30 OpenAPI, "Webhooks": each webhook carries one signal, so a member
        // change reads the members it names, or starts the member sync, and a group membership
        // change the role watch.
        if signal == "member" {
            match webhooks::named(body) {
                Some(members) => {
                    for member in members {
                        CongressusMemberChange { vereniging, member }.dispatch().await?;
                    }
                }
                None => CongressusMemberSync { vereniging }.dispatch().await.map(drop)?,
            }
        } else {
            CongressusRoleWatch { vereniging }.dispatch().await?;
        }

        Ok(())
    }
}

/// Draws a URL token of 256 bits.
fn token() -> laravel::Result<String> {
    let mut bytes = [0_u8; 32];
    SystemRandom::new().fill(&mut bytes).map_err(|_| WebhookError::Random)?;

    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn hash(token: &str) -> Vec<u8> {
    digest(&SHA256, token.as_bytes()).as_ref().to_vec()
}
