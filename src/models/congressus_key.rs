// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::congressus::Congressus;
use crate::encryption;
use crate::models::{AuditAction, AuditRecord, IntegrationPolicy, User, UserId, VerenigingId};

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
        let congressus = Congressus::new(key);
        congressus.check().await?;
        let vereniging = actor.vereniging_id;
        let existing = Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .lock_for_update()
            .first()
            .await?;
        let saved = match existing {
            Some(mut existing) => {
                let id = existing.id;
                update!(existing {
                    key: seal(vereniging, id, congressus.key()).await?,
                    saved_by: actor.id,
                    saved_at: laravel::now().timestamp(),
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
        let id = key.id;
        key.delete().await?;

        AuditRecord::write(Some(actor.id), AuditAction::CongressusKeyRemoved, id, Some(source)).await
    }
}

fn record(id: i64) -> String {
    format!("congressus_keys/{id}/key")
}

async fn seal(vereniging: VerenigingId, id: i64, key: &str) -> laravel::Result<Vec<u8>> {
    encryption::encrypt(vereniging, &record(id), key.as_bytes()).await
}
