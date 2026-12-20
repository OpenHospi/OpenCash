// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authorizable;
use laravel::db::{self, Json};
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::congressus::Congressus;
use crate::congressus::members::Status;
use crate::encryption;
use crate::models::{
    AuditAction, AuditRecord, CongressusMemberSync, CongressusSync, CongressusWebhook, IntegrationPolicy,
    RefusedInvoice, SyncOutcome, User, UserId, VerenigingId,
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
    /// The member statuses the member sync reads; `None` for every status that is neither archived
    /// nor deceased.
    #[default]
    pub member_statuses: Option<Json<Vec<i64>>>,
    /// The member statuses in use as the last member sync read them, encrypted.
    #[default]
    pub member_status_list: Option<Vec<u8>>,
    /// Whether the members the sync reads sign in and submit declaraties without a role.
    #[default]
    pub members_sign_in: bool,
    /// How the last member sync ended; none before the first.
    #[default]
    pub member_sync_outcome: Option<SyncOutcome>,
    /// When the last member sync read every member.
    #[default]
    pub members_synced_at: Option<Timestamp>,
    /// Whether Congressus refused the last webhook registration for lack of a right.
    #[default]
    pub webhook_refused: bool,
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
    /// earlier one, with an audit record, and queues the invoice and member syncs.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may connect integrations, a
    /// [`crate::congressus::CongressusError`] when the key
    /// does not work or Congressus does not answer (nothing is stored then), a
    /// [`crate::encryption::KeyError`], and the database's and the queue's error.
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
        // NOTE: decision on #1151 (owner, 2026-12-20): a saved key syncs at once; the zero delay
        // replaces the member sync's debounce for this dispatch only.
        CongressusMemberSync { vereniging }
            .dispatch()
            .delay(0.seconds())
            .await?;
        CongressusSync { vereniging }.dispatch().await?;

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
        // NOTE: decision on #995 (owner, 2026-12-20): the member list is the access list only
        // while it is connected; ASVS 5.0 7.4.2.
        User::end_member_sessions(actor.vereniging_id).await?;

        AuditRecord::write(Some(actor.id), AuditAction::CongressusKeyRemoved, id, Some(source)).await
    }
}

impl CongressusKey {
    /// Sets which member statuses the member sync reads (`None` for the default) and whether those
    /// members sign in, with an audit record, and queues a sync. Switching sign-in off ends the
    /// sessions of the members without a role.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may connect integrations, a `404` without a key, and the
    /// database's and the queue's error.
    // NOTE: decision on #995 (owner, 2026-12-19): the switch is on by default; off, the sync still
    // keeps the relaties, and only role holders sign in.
    pub async fn set_members(actor: &User, statuses: Option<Vec<i64>>, sign_in: bool) -> laravel::Result<()> {
        actor.authorize(IntegrationPolicy::connect, ()).await?;
        let vereniging = actor.vereniging_id;
        let mut key = Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)?;
        let id = key.id;
        let ended = key.members_sign_in && !sign_in;
        update!(key {
            member_statuses: statuses.map(Json),
            members_sign_in: sign_in,
        })
        .await?;
        if ended {
            User::end_member_sessions(vereniging).await?;
        }
        AuditRecord::write(Some(actor.id), AuditAction::MemberAccessChanged, id, None).await?;
        CongressusMemberSync { vereniging }.dispatch().await.map(drop)
    }

    /// Records how a member sync of `vereniging` ended.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn record_member_sync(vereniging: VerenigingId, outcome: SyncOutcome) -> laravel::Result<()> {
        let Some(mut key) = Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(());
        };
        let members_synced_at = if outcome == SyncOutcome::Synced {
            Some(laravel::now().timestamp())
        } else {
            key.members_synced_at
        };
        update!(key {
            member_sync_outcome: Some(outcome),
            members_synced_at,
        })
        .await
        .map(drop)
    }

    /// Records whether Congressus refused the webhook registration for lack of a right.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn record_webhook(vereniging: VerenigingId, refused: bool) -> laravel::Result<()> {
        let Some(mut key) = Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(());
        };
        if key.webhook_refused == refused {
            return Ok(());
        }
        update!(key {
            webhook_refused: refused
        })
        .await
        .map(drop)
    }

    /// Stores the member statuses in use, as the member sync read them.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) and the database's error.
    pub async fn keep_statuses(vereniging: VerenigingId, statuses: &[Status]) -> laravel::Result<()> {
        let Some(mut key) = Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(());
        };
        let list = encryption::encrypt(
            vereniging,
            &encryption::record("congressus_keys", key.id, "member_status_list"),
            &serde_json::to_vec(statuses)?,
        )
        .await?;
        update!(key {
            member_status_list: Some(list)
        })
        .await
        .map(drop)
    }

    /// Returns the member statuses in use as the last member sync read them; none before it ran.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the list does not decrypt for this row.
    pub async fn statuses(&self) -> laravel::Result<Option<Vec<Status>>> {
        let Some(sealed) = &self.member_status_list else {
            return Ok(None);
        };
        let list = encryption::decrypt(
            self.vereniging_id,
            &encryption::record("congressus_keys", self.id, "member_status_list"),
            sealed,
        )
        .await?;

        Ok(Some(serde_json::from_slice(&list)?))
    }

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
