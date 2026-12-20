// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The person's own name and e-mail address, under Mijn account, Profiel.

use laravel::errors::Status;
use laravel::model::update;

use crate::encryption;
use crate::mail::EmailConfirmation;
use crate::models::{AuditAction, AuditRecord, CongressusKey, User, UserId};

/// How long the link that confirms a new e-mail address works, in hours.
// NOTE: ASVS 5.0 6.4.1: a link sent to an address expires after a short period; the same 24 hours
// as an invitation link.
pub const EMAIL_CONFIRMATION_LIFETIME: i64 = 24;

/// Why a change of the profile is refused.
#[derive(Debug, thiserror::Error, Status)]
pub enum ProfileError {
    /// Congressus keeps the name and the address of a synced member.
    #[error("Congressus keeps the name and the e-mail address")]
    #[status(403)]
    Synced,
    /// The link names an address the user no longer waits for, or it is too old.
    #[error("the confirmation link no longer works")]
    #[status(410)]
    Voided,
    /// Another account of the vereniging has the new address.
    #[error("another account has the address")]
    #[status(422)]
    Taken,
}

impl User {
    /// Tells whether the Congressus member sync keeps the user's name and e-mail address current,
    /// so the user changes them in Congressus.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: decision on #1091 (2026-12-20): for a synced member Congressus is the source.
    pub async fn synced(&self) -> laravel::Result<bool> {
        if self.congressus_member_index.is_none() {
            return Ok(false);
        }
        Ok(CongressusKey::of(self.vereniging_id).await?.is_some())
    }

    /// Changes the user's own name, with an audit record. Returns whether it changed.
    ///
    /// # Errors
    ///
    /// Returns [`ProfileError::Synced`] for a synced member, and the encryption's and database's error.
    pub async fn rename(&mut self, name: &str) -> laravel::Result<bool> {
        if self.synced().await? {
            return Err(ProfileError::Synced.into());
        }
        if self.person().await?.name == name {
            return Ok(false);
        }
        let record = encryption::record("users", self.id, "name");
        let name = encryption::encrypt(self.vereniging_id, &record, name.as_bytes()).await?;
        update!(self { name }).await?;
        AuditRecord::write(Some(self.id), AuditAction::NameChanged, self.id.into(), None).await?;

        Ok(true)
    }

    /// Keeps `email` as the address the user waits to confirm, replacing an earlier one and its
    /// link, and sends the confirmation link to it.
    ///
    /// # Errors
    ///
    /// Returns [`ProfileError::Synced`] for a synced member, and the encryption's, database's and
    /// queue's error.
    pub async fn ask_email_change(&mut self, email: &str) -> laravel::Result<()> {
        if self.synced().await? {
            return Err(ProfileError::Synced.into());
        }
        let record = encryption::record("users", self.id, "pending_email");
        let pending_email = Some(encryption::encrypt(self.vereniging_id, &record, email.as_bytes()).await?);
        let at = laravel::now().timestamp();
        update!(self {
            pending_email,
            pending_email_at: Some(at),
        })
        .await?;
        AuditRecord::write(Some(self.id), AuditAction::EmailChangeAsked, self.id.into(), None).await?;

        EmailConfirmation {
            vereniging: self.vereniging_id,
            user: self.id,
            asked: at.as_microsecond(),
        }
        .dispatch()
        .await
        .map(drop)
    }

    /// Decrypts the address the user waits to confirm, while there is one.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when it does not decrypt for this user.
    pub async fn decrypt_pending_email(&self) -> laravel::Result<Option<String>> {
        let Some(sealed) = &self.pending_email else {
            return Ok(None);
        };
        let record = encryption::record("users", self.id, "pending_email");
        encryption::decrypt_text(self.vereniging_id, &record, sealed)
            .await
            .map(Some)
    }

    /// Tells whether the address asked at `asked` (microseconds) still waits within the link's
    /// lifetime; a later request voids the earlier link.
    fn waits(&self, asked: i64) -> bool {
        self.pending_email_at.is_some_and(|at| {
            at.as_microsecond() == asked
                && laravel::now().timestamp().duration_since(at).as_hours() < EMAIL_CONFIRMATION_LIFETIME
        })
    }

    /// Finds user `id` of the current vereniging while the address asked at `asked` (microseconds)
    /// still waits within the link's lifetime.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn awaiting_email(id: UserId, asked: i64) -> laravel::Result<Option<Self>> {
        Ok(Self::find(id).await?.filter(|user| user.waits(asked)))
    }

    /// Makes the address user `id` asked at `asked` the user's e-mail address, with its blind
    /// index in the vereniging and on the sign-in screen, and an audit record. Returns the old
    /// address, which hears of the change.
    ///
    /// # Errors
    ///
    /// Returns [`ProfileError::Voided`] for a used or old link, [`ProfileError::Synced`] for a
    /// synced member, [`ProfileError::Taken`] when another account of the vereniging has the
    /// address, and the encryption's and database's error.
    // NOTE: ASVS 5.0 6.3.7 and decision on #1091 (owner, 2026-12-20): the new address counts only
    // once its link is opened; docs/ARCHITECTURE.md 4.4: the sign-in screen finds the account by
    // `sign_in_index`, so it moves with the address.
    pub async fn confirm_email(id: UserId, asked: i64) -> laravel::Result<String> {
        let mut user = Self::query()
            .filter(Self::id.eq(id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        let waits = user.waits(asked);
        let Some(new) = user.decrypt_pending_email().await?.filter(|_| waits) else {
            return Err(ProfileError::Voided.into());
        };
        if user.synced().await? {
            return Err(ProfileError::Synced.into());
        }
        let old = user.person().await?.email;
        let vereniging = user.vereniging_id;
        let lower = new.to_lowercase();
        let email_index = Self::index_of_email(vereniging, &lower).await?;
        // NOTE: while a data key replacement runs, a row not yet reindexed holds the index under
        // the retiring key, as `register_as` checks too.
        let retiring = encryption::retiring_blind_index(vereniging, "users.email", lower.as_bytes()).await?;
        let taken = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & !Self::id.eq(id))
            .filter(
                Self::email_index.is_in(
                    [Some(email_index.clone()), retiring]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>(),
                ),
            )
            .exists()
            .await?;
        if taken {
            return Err(ProfileError::Taken.into());
        }
        let record = encryption::record("users", id, "email");
        let email = encryption::encrypt(vereniging, &record, new.as_bytes()).await?;
        let sign_in_index = Some(encryption::sign_in_index(&lower).await?);
        update!(user {
            email,
            email_index,
            sign_in_index,
            pending_email: None,
            pending_email_at: None,
        })
        .await?;
        AuditRecord::write(Some(id), AuditAction::EmailChanged, id.into(), None).await?;

        Ok(old)
    }
}
