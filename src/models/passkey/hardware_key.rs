// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A vereniging's requirement of a hardware security key, or another passkey that cannot be backed
//! up, for every role that reads the whole ledger.

use laravel::auth::Authorizable;
use laravel::db;
use laravel::prelude::*;
use webauthn_rs::prelude::{Credential as WebauthnCredential, Passkey as Credential};

use super::Passkey;
use crate::mail::HardwareKeyNotice;
use crate::models::{AuditAction, AuditRecord, LedgerPolicy, Role, RoleKind, User, UserId, Vereniging, VerenigingId};

/// Tells whether a passkey can never leave its authenticator: its backup-eligible flag is off.
// NOTE: WebAuthn Level 3, 6.1 and 6.1.3: without attestation the BE flag is the only sign of a
// device-bound credential; BE cannot change over a credential's life.
pub fn device_bound(credential: &Credential) -> bool {
    !WebauthnCredential::from(credential.clone()).backup_eligible
}

impl Vereniging {
    /// Tells whether the vereniging requires a device-bound passkey of its roles.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn hardware_key_required(id: VerenigingId) -> laravel::Result<bool> {
        db::query!("SELECT hardware_key_required FROM verenigingen WHERE id = {id}")
            .scalar::<bool>()
            .await?
            .or_abort(404)
    }

    /// Switches the requirement of a device-bound passkey for the vereniging's roles on or off,
    /// records it and tells the bestuur.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and the database's error.
    // NOTE: decision on #444 (2026-12-17): the penningmeester switches it, audited, with a notice to
    // the bestuur.
    pub async fn require_hardware_key(actor: &User, on: bool) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let id = actor.vereniging_id;
        db::query!("UPDATE verenigingen SET hardware_key_required = {on} WHERE id = {id}")
            .update()
            .await?;
        AuditRecord::write(
            Some(actor.id),
            AuditAction::HardwareKeyRequirementSwitched,
            id.into(),
            None,
        )
        .await?;
        let bestuur = Role::current()
            .filter(Role::vereniging_id.eq(id))
            .filter(Role::kind.is_in(RoleKind::BESTUUR))
            .get()
            .await?;
        for role in bestuur {
            HardwareKeyNotice {
                vereniging: id,
                recipient: role.user_id,
                on,
            }
            .dispatch()
            .await?;
        }

        Ok(())
    }
}

impl Passkey {
    /// Tells whether `user` needs a passkey that cannot be backed up: the vereniging requires one,
    /// and the user holds a role or is invited to one. Every role reads the whole ledger.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: decision on #444 (2026-12-17): the requirement covers every role that reads the whole
    // ledger, a stronger factor for them as ASVS 5.0 6.3.3 asks at level 3.
    pub async fn needs_hardware_key(user: &User) -> laravel::Result<bool> {
        Ok(db::query!(
            "SELECT v.hardware_key_required AND (
                 EXISTS (SELECT 1 FROM roles WHERE user_id = {user.id} AND ended_at IS NULL)
                 OR COALESCE((SELECT kind IS NOT NULL AND accepted_at IS NULL FROM invitations
                              WHERE user_id = {user.id} ORDER BY id DESC LIMIT 1), false))
             FROM verenigingen v WHERE v.id = {user.vereniging_id}"
        )
        .scalar::<bool>()
        .await?
        .unwrap_or(false))
    }

    /// Tells whether `user` holds a passkey that cannot be backed up.
    pub(super) async fn holds_device_bound(user: &User) -> laravel::Result<bool> {
        Ok(Self::of(user)
            .await?
            .iter()
            .any(|(_, credential)| device_bound(credential)))
    }

    /// Records a refused passkey that can be backed up, in a transaction of its own when no request
    /// holds one, so the record stays when the refused ceremony rolls back.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn record_synced_refusal(vereniging: VerenigingId, user: UserId) -> laravel::Result<()> {
        vereniging
            .scope(async || AuditRecord::write(Some(user), AuditAction::SyncedPasskeyRefused, user.into(), None).await)
            .await
    }
}
