// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A vereniging's requirement of a hardware security key, or another passkey that cannot be backed
//! up, for every role that reads the whole ledger.

use laravel::auth::Authorizable;
use laravel::db;
use laravel::mail::{self, Mailable};
use laravel::queue::{Queueable, job};
use serde_json::Value;
use webauthn_rs::prelude::{Credential as WebauthnCredential, Passkey as Credential};

use super::{Passkey, PasskeyError};
use crate::http::handlers::language::Locale;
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
            .filter(Role::kind.is_in([RoleKind::Penningmeester, RoleKind::Bestuur]))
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
    /// Tells whether `user`, who holds or is offered a role when `role` is true, must use a
    /// device-bound passkey in the vereniging.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn needs_hardware_key(user: &User, role: bool) -> laravel::Result<bool> {
        Ok(role && Vereniging::hardware_key_required(user.vereniging_id).await?)
    }

    /// Refuses a new passkey that can be backed up while the user must use a device-bound one.
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::NotDeviceBound`] for such a passkey, and the database's error.
    pub(super) async fn refuse_synced(user: &User, role: bool, credential: &Credential) -> laravel::Result<()> {
        if !device_bound(credential) && Self::needs_hardware_key(user, role).await? {
            return Err(PasskeyError::NotDeviceBound.into());
        }

        Ok(())
    }

    /// Records a refusal of a passkey that can be backed up, in a transaction of its own, so the
    /// record stays when the refused request rolls back.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn record_synced_refusal(user: &User) -> laravel::Result<()> {
        user.vereniging_id
            .scope(async || {
                AuditRecord::write(Some(user.id), AuditAction::SyncedPasskeyRefused, user.id.into(), None).await
            })
            .await
    }
}

/// The e-mail that tells the bestuur the penningmeester switched the hardware-key requirement.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.hardware-key")]
pub struct HardwareKeyMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    change: &'static str,
    vereniging: String,
}

impl HardwareKeyMail {
    /// Writes the notice that the requirement went on or off in `vereniging`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, on: bool, vereniging: &str) -> laravel::Result<Self> {
        let change = if on { "hardware_key_on" } else { "hardware_key_off" };
        let (t, subject) = crate::mail::strings(locale, change)?;
        let why = crate::mail::why(&t, change)?.replace(":vereniging", vereniging);

        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            change,
            vereniging: vereniging.to_owned(),
        })
    }
}

/// The job that sends [`HardwareKeyMail`] to one member of the bestuur.
///
/// It waits on the queue with ids only; the address is decrypted when it runs.
#[derive(Debug, Queueable)]
pub struct HardwareKeyNotice {
    pub vereniging: VerenigingId,
    pub recipient: UserId,
    pub on: bool,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "passkey.hardware_key_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl HardwareKeyNotice {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let (person, notice) = vereniging
            .scope(async || {
                let recipient = User::query()
                    .filter(User::vereniging_id.eq(vereniging))
                    .filter(User::id.eq(self.recipient))
                    .first_or_fail()
                    .await?;
                let name = Vereniging::find_or_fail(vereniging).await?.name;
                let notice = HardwareKeyMail::new(recipient.language().await?, self.on, &name)?;

                Ok((recipient.person().await?, notice))
            })
            .await?;

        mail::to(&person).send(notice).await.map(drop)
    }
}
