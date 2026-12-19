// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A signed-in user's own passkeys: listing, naming, adding and removing them.

use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use webauthn_rs::prelude::{
    CreationChallengeResponse, Passkey as Credential, PasskeyRegistration, RegisterPublicKeyCredential, Webauthn,
};

use super::notice::{PasskeyChange, PasskeyNotice};
use super::{Passkey, PasskeyError, lock, registration};
use crate::encryption;
use crate::models::{AuditAction, AuditRecord, Role, RoleKind, User};

impl Passkey {
    /// Returns the passkeys of a signed-in user with their decrypted credentials, oldest first.
    ///
    /// # Errors
    ///
    /// Returns the database's error, or the key service's when a credential cannot be decrypted.
    pub async fn of(user: &User) -> laravel::Result<Vec<(Self, Credential)>> {
        let rows = Self::query()
            .filter(Self::user_id.eq(user.id))
            .order_by(Self::id)
            .get()
            .await?;
        let mut passkeys = Vec::with_capacity(rows.len());
        for row in rows {
            let opened = encryption::decrypt(
                user.vereniging_id,
                &encryption::record("passkeys", row.id, "passkey"),
                &row.passkey,
            )
            .await?;
            let credential = serde_json::from_slice(&opened)?;
            passkeys.push((row, credential));
        }

        Ok(passkeys)
    }

    /// Decrypts the name the user gave the passkey.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](crate::encryption::KeyError) when the name does not decrypt for this
    /// passkey.
    pub async fn label(&self) -> laravel::Result<String> {
        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("passkeys", self.id, "name"),
            &self.name,
        )
        .await
    }

    /// Gives a passkey of a signed-in user another name.
    ///
    /// # Errors
    ///
    /// Returns a `404` for a passkey that is not the user's, and the database's error.
    pub async fn rename(user: &User, id: i64, name: &str) -> laravel::Result<()> {
        let mut row = Self::query()
            .filter(Self::vereniging_id.eq(user.vereniging_id))
            .filter(Self::user_id.eq(user.id))
            .filter(Self::id.eq(id))
            .first_or_fail()
            .await?;
        let name = encryption::encrypt(
            user.vereniging_id,
            &encryption::record("passkeys", row.id, "name"),
            name.as_bytes(),
        )
        .await?;

        update!(row { name }).await.map(drop)
    }

    /// Starts adding another passkey for a signed-in user. The options list the user's passkeys, so
    /// an authenticator that holds one already refuses (WebAuthn Level 3, 5.4, `excludeCredentials`).
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::Refused`] when no challenge can be made, and the database's error.
    pub async fn start_adding(
        webauthn: &Webauthn,
        user: &User,
        held: &[Credential],
    ) -> laravel::Result<(CreationChallengeResponse, PasskeyRegistration)> {
        let held = held.iter().map(|credential| credential.cred_id().clone()).collect();

        registration(webauthn, user.vereniging_id, user.id, &user.person().await?, Some(held))
    }

    /// Stores another passkey of a signed-in user and queues the notice of it.
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::Refused`] when the answer does not verify or the credential is
    /// already stored, and the database's error.
    pub async fn add(
        webauthn: &Webauthn,
        user: &User,
        answer: &RegisterPublicKeyCredential,
        state: &PasskeyRegistration,
        name: &str,
    ) -> laravel::Result<i64> {
        let credential = webauthn
            .finish_passkey_registration(answer, state)
            .map_err(|_| PasskeyError::Refused)?;
        lock(user).await?;

        let id = Self::store(user, &credential, name).await.map_err(|error| {
            if db::is_unique_violation(&error) {
                PasskeyError::Refused.into()
            } else {
                error
            }
        })?;
        Self::notify(user, PasskeyChange::Added).await?;

        Ok(id)
    }

    /// Removes a passkey of a signed-in user, never the last one, and queues the notice of it.
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::Last`] for the user's only passkey, a `404` for a passkey that is
    /// not the user's, and the database's error.
    pub async fn remove(user: &User, id: i64) -> laravel::Result<()> {
        // The lock keeps two removals at once from taking the last two passkeys.
        lock(user).await?;
        let held = Self::query().filter(Self::user_id.eq(user.id)).count().await?;
        let removed = Self::query()
            .filter(Self::user_id.eq(user.id))
            .filter(Self::id.eq(id))
            .first()
            .await?
            .or_abort(404)?;
        if held < 2 {
            return Err(PasskeyError::Last.into());
        }
        removed.delete().await?;
        AuditRecord::write(Some(user.id), AuditAction::PasskeyRemoved, id, None).await?;

        Self::notify(user, PasskeyChange::Removed).await
    }

    /// Queues one notice of `change` for the user; for a change to a penningmeester's passkeys, or a
    /// reset, for each other current penningmeester and bestuurslid as well.
    // NOTE: ASVS 5.0 6.3.7; decision 12 on #759 (2026-12-18): others hear only of the penningmeester's
    // passkeys, so a takeover of the only penningmeester reaches a second person, and of every reset.
    pub(crate) async fn notify(user: &User, change: PasskeyChange) -> laravel::Result<()> {
        let holders = || Role::current().filter(Role::vereniging_id.eq(user.vereniging_id));
        let penningmeester = holders()
            .filter(Role::user_id.eq(user.id))
            .filter(Role::kind.eq(RoleKind::Penningmeester))
            .exists()
            .await?;
        let others = if penningmeester || change.tells_the_bestuur() {
            holders()
                .filter(Role::kind.is_in([RoleKind::Penningmeester, RoleKind::Bestuur]))
                .filter(Role::user_id.ne(user.id))
                .get()
                .await?
        } else {
            Vec::new()
        };
        let recipients = std::iter::once(user.id).chain(others.iter().map(|role| role.user_id));
        for recipient in recipients {
            PasskeyNotice {
                vereniging: user.vereniging_id,
                user: user.id,
                recipient,
                change,
            }
            .dispatch()
            .await?;
        }

        Ok(())
    }
}
