// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authorizable;
use laravel::db::{self, Json};
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::congressus::Congressus;
use crate::encryption;
use crate::models::{
    AuditAction, AuditRecord, CongressusWebhook, IntegrationPolicy, RefusedInvoice, SyncOutcome, User, UserId,
    VerenigingId,
};

/// The Congressus API key a vereniging gave OpenCash (`docs/ARCHITECTURE.md` 4.4). A vereniging has
/// at most one.
#[model(table = "congressus_keys")]
pub struct CongressusKey {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    /// Encrypted as record `congressus_keys/<id>/key`; never shown or logged.
    pub key: Vec<u8>,
    pub saved_by: UserId,
    #[default]
    pub saved_at: Timestamp,
    /// How the last sale invoice sync ended; none before the first.
    #[default]
    pub sync_outcome: Option<SyncOutcome>,
    /// When the last sync read every page.
    #[default]
    pub synced_at: Option<Timestamp>,
    /// When a sync last ended, however it ended.
    #[default]
    pub sync_attempted_at: Option<Timestamp>,
    /// When a sync last read every invoice of the open boekjaren.
    #[default]
    pub swept_at: Option<Timestamp>,
    /// The invoices the last sync refused, by Congressus id and field.
    #[default]
    pub refused: Json<Vec<RefusedInvoice>>,
}

impl CongressusKey {
    /// Returns the Congressus API key of `vereniging`, if it has one.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn of(vereniging: VerenigingId) -> laravel::Result<Option<Self>> {
        Self::query().filter(Self::vereniging_id.eq(vereniging)).first().await
    }

    /// Checks `key` against Congressus and stores it for `actor`'s vereniging, or replaces the
    /// earlier one, with an audit record.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may connect integrations, a
    /// [`crate::congressus::CongressusError`] when the key
    /// does not work or Congressus does not answer (nothing is stored then), a
    /// [`crate::encryption::KeyError`] and the database's error.
    pub async fn save(actor: &User, key: String, source: &str) -> laravel::Result<Self> {
        actor.authorize(IntegrationPolicy::connect, ()).await?;
        let congressus = Congressus::new(actor.vereniging_id, key);
        congressus.check().await?;
        let vereniging = actor.vereniging_id;
        let existing = Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .lock_for_update()
            .first()
            .await?;
        let saved = match existing {
            Some(mut existing) => {
                // The new key may be of another administration, whose webhooks the watch registers.
                CongressusWebhook::unregister(vereniging, &existing.api().await?).await?;
                let id = existing.id;
                update!(existing {
                    key: seal(vereniging, id, congressus.key()).await?,
                    saved_by: actor.id,
                    saved_at: laravel::now().timestamp(),
                    sync_outcome: None,
                    sync_attempted_at: None,
                    refused: Json(Vec::new()),
                })
                .await?;
                existing
            }
            None => {
                // The id comes first, because it is bound into the ciphertext.
                let id = db::query!("SELECT nextval('congressus_keys_id_seq')")
                    .scalar::<i64>()
                    .await?
                    .or_abort(500)?;
                create!(CongressusKey {
                    id,
                    vereniging_id: vereniging,
                    key: seal(vereniging, id, congressus.key()).await?,
                    saved_by: actor.id,
                })
                .await?
            }
        };
        AuditRecord::write(Some(actor.id), AuditAction::CongressusKeySaved, saved.id, Some(source)).await?;

        Ok(saved)
    }

    /// Removes the key of `actor`'s vereniging, with an audit record.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may connect integrations, a `404` without a key, and the
    /// database's error.
    pub async fn remove(actor: &User, source: &str) -> laravel::Result<()> {
        actor.authorize(IntegrationPolicy::connect, ()).await?;
        let key = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id))
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)?;
        CongressusWebhook::unregister(actor.vereniging_id, &key.api().await?).await?;
        let id = key.id;
        key.delete().await?;

        AuditRecord::write(Some(actor.id), AuditAction::CongressusKeyRemoved, id, Some(source)).await
    }
}

impl CongressusKey {
    /// Returns the API with the decrypted key.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the key does not decrypt for this row.
    pub async fn api(&self) -> laravel::Result<Congressus> {
        let key = encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("congressus_keys", self.id, "key"),
            &self.key,
        )
        .await?;

        Ok(Congressus::new(self.vereniging_id, key))
    }

    /// Records how a sync of `vereniging` ended; `refused` is none when the sync read no page, and
    /// `swept` says whether it read every invoice rather than only the changed ones.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn record_sync(
        vereniging: VerenigingId,
        outcome: SyncOutcome,
        refused: Option<Vec<RefusedInvoice>>,
        swept: bool,
    ) -> laravel::Result<()> {
        let Some(mut key) = Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(());
        };
        let now = laravel::now().timestamp();
        let synced_at = if outcome == SyncOutcome::Synced {
            Some(now)
        } else {
            key.synced_at
        };
        let swept_at = if outcome == SyncOutcome::Synced && swept {
            Some(now)
        } else {
            key.swept_at
        };
        let mut kept = std::mem::take(&mut key.refused).0;
        let refused = Json(match refused {
            // A read of changed invoices refuses only what it read; a sweep says it all again.
            Some(refused) if !swept => {
                kept.extend(refused);
                kept.sort_by(|a, b| (a.id, &a.field).cmp(&(b.id, &b.field)));
                kept.dedup();
                kept
            }
            Some(refused) => refused,
            None => kept,
        });
        update!(key {
            sync_outcome: Some(outcome),
            synced_at,
            sync_attempted_at: Some(now),
            swept_at,
            refused,
        })
        .await
        .map(drop)
    }
}

async fn seal(vereniging: VerenigingId, id: i64, key: &str) -> laravel::Result<Vec<u8>> {
    encryption::encrypt(
        vereniging,
        &encryption::record("congressus_keys", id, "key"),
        key.as_bytes(),
    )
    .await
}
