// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The reset of another user's passkeys, for a person who lost them and has no recovery code: the
//! passkeys are revoked, the sessions end and a new invitation enrols a new passkey. A handover is a
//! reset that gives the account to a new person: it takes their name and drops the issuer link too.

use laravel::auth::Authorizable;
use laravel::db::{self, Builder};
use laravel::errors::Status;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;

use super::notice::PasskeyChange;
use super::{Passkey, lock};
use crate::encryption;
use crate::models::{AuditAction, AuditRecord, Invitation, RoleKind, RolePolicy, User, UserId, VerenigingId};

/// Why a reset cannot start or be confirmed.
#[derive(Debug, thiserror::Error, Status)]
pub enum ResetError {
    /// Nobody resets their own passkeys; the own account has the recovery codes.
    #[error("the own passkeys are not reset")]
    #[status(422)]
    Own,
    /// The user holds no passkey, so an open invitation already enrols one.
    #[error("the user holds no passkey")]
    #[status(422)]
    NoPasskey,
    /// The proposal is older than [`PasskeyReset::LIFETIME_DAYS`] and can no longer be confirmed or
    /// withdrawn.
    #[error("the proposal expired")]
    #[status(422)]
    Expired,
}

/// A reset of a user's passkeys: done at once by the penningmeester, or for a penningmeester
/// proposed by one bestuurslid and confirmed by a second.
#[model]
pub struct PasskeyReset {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub user_id: UserId,
    pub proposed_by: UserId,
    #[default]
    pub proposed_at: Timestamp,
    pub confirmed_by: Option<UserId>,
    pub confirmed_at: Option<Timestamp>,
    pub withdrawn_at: Option<Timestamp>,
    pub expired_at: Option<Timestamp>,
    /// Whether the reset gives the account to a new person.
    pub handover: bool,
    /// The new person's name of a handover, encrypted as record `passkey_resets/<id>/handover_name`
    /// until the handover is carried out, withdrawn or expired.
    pub handover_name: Option<Vec<u8>>,
}

impl PasskeyReset {
    /// The days a proposal waits for a second bestuurslid before it expires.
    // NOTE: decision on #443 (2026-12-18).
    pub const LIFETIME_DAYS: i64 = 7;

    /// Resets the passkeys of another user of the actor's vereniging, or, when that user is a
    /// penningmeester, proposes the reset for a second bestuurslid to confirm. With `handover` the
    /// reset gives the account to the new person of that name, who may not hold a passkey yet.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not reset this user, a `404` when the user is not in the
    /// vereniging, [`ResetError::Own`] for the actor's own account and [`ResetError::NoPasskey`]
    /// for a reset of a user without a passkey.
    // NOTE: decision on #443 (2026-12-17): the penningmeester resets another person; the
    // penningmeester's own reset takes a bestuurslid and a second one, as appointing one does.
    pub async fn start(actor: &User, user: UserId, handover: Option<&str>) -> laravel::Result<Self> {
        actor.authorize(RolePolicy::appoint, ()).await?;
        let target = Self::target(actor, user, handover.is_none()).await?;
        let penningmeester = target
            .role()
            .await?
            .is_some_and(|role| role.kind == RoleKind::Penningmeester);
        if !penningmeester {
            actor.authorize(RolePolicy::change, ()).await?;
        }
        let now = laravel::now().timestamp();
        if !penningmeester {
            let reset = Self::begin(actor.vereniging_id, user, actor.id, handover, Some(now)).await?;
            return reset.carry_out(actor, target).await;
        }
        let open = Self::open(actor.vereniging_id)
            .filter(Self::user_id.eq(user))
            .lock_for_update()
            .first()
            .await?;
        if let Some(open) = open {
            if !open.expired() {
                return Ok(open);
            }
            open.expire().await?;
        }
        let reset = Self::begin(actor.vereniging_id, user, actor.id, handover, None).await?;
        AuditRecord::write(Some(actor.id), AuditAction::PasskeyResetProposed, reset.id, None).await?;
        Passkey::notify(&target, PasskeyChange::ResetProposed).await?;

        Ok(reset)
    }

    /// Confirms the open proposal another bestuurslid made to reset a user's passkeys, and resets
    /// them.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not in the bestuur, a `404` when nobody else proposed a
    /// reset of the user, [`ResetError::Own`] for the actor's own account and
    /// [`ResetError::Expired`] for a proposal older than [`Self::LIFETIME_DAYS`].
    pub async fn confirm(actor: &User, user: UserId) -> laravel::Result<Self> {
        actor.authorize(RolePolicy::appoint, ()).await?;
        let target = Self::target(actor, user, false).await?;
        let mut reset = Self::open(actor.vereniging_id)
            .filter(Self::user_id.eq(user))
            .filter(Self::proposed_by.ne(actor.id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        if reset.expired() {
            return Err(ResetError::Expired.into());
        }
        update!(reset {
            confirmed_by: actor.id,
            confirmed_at: laravel::now().timestamp(),
        })
        .await?;

        reset.carry_out(actor, target).await
    }

    /// Gives the actor's own account to the new person of that name at once; the caller checked a
    /// fresh sign-in first (ASVS 5.0 7.5.1).
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` holds no role in the bestuur, a [`KeyError`](crate::encryption::KeyError)
    /// when the data key cannot be unwrapped, and the database's error.
    // NOTE: owner decision on #853 (2026-12-19): the holder hands over the own account in one step.
    pub async fn hand_over_own(actor: &User, name: &str) -> laravel::Result<Self> {
        actor.authorize(RolePolicy::appoint, ()).await?;
        lock(actor).await?;
        let now = laravel::now().timestamp();
        let reset = Self::begin(actor.vereniging_id, actor.id, actor.id, Some(name), Some(now)).await?;

        reset.carry_out(actor, actor.clone()).await
    }

    /// Withdraws the actor's own open proposal to reset a user's passkeys.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not in the bestuur, a `404` when the actor has no open
    /// proposal for the user and [`ResetError::Expired`] for one older than [`Self::LIFETIME_DAYS`].
    // NOTE: decision on #443 (2026-12-18): only the proposer withdraws, before a second bestuurslid
    // confirms.
    pub async fn withdraw(actor: &User, user: UserId) -> laravel::Result<Self> {
        actor.authorize(RolePolicy::appoint, ()).await?;
        let mut reset = Self::open(actor.vereniging_id)
            .filter(Self::user_id.eq(user))
            .filter(Self::proposed_by.eq(actor.id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        if reset.expired() {
            return Err(ResetError::Expired.into());
        }
        update!(reset {
            withdrawn_at: laravel::now().timestamp(),
            handover_name: None,
        })
        .await?;
        AuditRecord::write(Some(actor.id), AuditAction::PasskeyResetWithdrawn, reset.id, None).await?;

        Ok(reset)
    }

    /// The proposals of the vereniging that are neither confirmed, withdrawn nor marked expired;
    /// one may still be past [`Self::LIFETIME_DAYS`].
    pub fn open(vereniging: VerenigingId) -> Builder<Self> {
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .filter(Self::confirmed_at.is_null())
            .filter(Self::withdrawn_at.is_null())
            .filter(Self::expired_at.is_null())
    }

    /// Tells whether an unconfirmed proposal is older than [`Self::LIFETIME_DAYS`].
    #[must_use]
    pub fn expired(&self) -> bool {
        self.proposed_at.plus(Self::LIFETIME_DAYS.days()).is_past()
    }

    /// Marks every open proposal of every vereniging that is past [`Self::LIFETIME_DAYS`] as
    /// expired, each vereniging inside its own scope; the schedule runs it every hour.
    ///
    /// # Errors
    ///
    /// Returns the database's error; the verenigingen done before it keep their expiry.
    pub async fn expire_lapsed() -> laravel::Result<()> {
        let before = laravel::now().timestamp().minus(Self::LIFETIME_DAYS.days());
        let verenigingen = db::query!("SELECT verenigingen_with_open_passkey_resets({before})")
            .select_as::<VerenigingId>()
            .await?;
        for vereniging in verenigingen {
            vereniging
                .scope(async || {
                    let lapsed = Self::open(vereniging)
                        .filter(Self::proposed_at.lt(before))
                        .lock_for_update()
                        .get()
                        .await?;
                    for reset in lapsed {
                        reset.expire().await?;
                    }
                    Ok(())
                })
                .await?;
        }

        Ok(())
    }

    /// Marks a proposal past its lifetime as expired, at the moment it expired.
    async fn expire(mut self) -> laravel::Result<()> {
        let at = self.proposed_at.plus(Self::LIFETIME_DAYS.days());
        update!(self {
            expired_at: at,
            handover_name: None,
        })
        .await?;
        AuditRecord::write(None, AuditAction::PasskeyResetExpired, self.id, None).await
    }

    /// Starts a reset of `user` proposed by `by`, confirmed by the same at `confirmed` when given,
    /// with the new person's name of a handover encrypted under the reset's id.
    async fn begin(
        vereniging: VerenigingId,
        user: UserId,
        by: UserId,
        handover: Option<&str>,
        confirmed: Option<Timestamp>,
    ) -> laravel::Result<Self> {
        // The id comes first, because it is bound into the ciphertext.
        let id = db::query!("SELECT nextval('passkey_resets_id_seq')")
            .scalar::<i64>()
            .await?
            .or_abort(500)?;
        let handover_name = match handover {
            Some(name) => {
                let record = encryption::record("passkey_resets", id, "handover_name");
                Some(encryption::encrypt(vereniging, &record, name.as_bytes()).await?)
            }
            None => None,
        };
        create!(PasskeyReset {
            id,
            user_id: user,
            proposed_by: by,
            proposed_at: laravel::now().timestamp(),
            confirmed_by: confirmed.map(|_| by),
            confirmed_at: confirmed,
            handover: handover.is_some(),
            handover_name,
        })
        .await
    }

    /// Returns the new person's name of a handover, none for a reset.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](crate::encryption::KeyError) when the name does not decrypt.
    pub async fn new_name(&self) -> laravel::Result<Option<String>> {
        let Some(sealed) = &self.handover_name else {
            return Ok(None);
        };
        let record = encryption::record("passkey_resets", self.id, "handover_name");

        Ok(Some(
            encryption::decrypt_text(self.vereniging_id, &record, sealed).await?,
        ))
    }

    /// Finds another user of the actor's vereniging, who must hold a passkey when `holds_passkey`,
    /// and locks the user's row so the passkeys change one at a time.
    async fn target(actor: &User, user: UserId, holds_passkey: bool) -> laravel::Result<User> {
        if user == actor.id {
            return Err(ResetError::Own.into());
        }
        let target = User::query()
            .filter(User::vereniging_id.eq(actor.vereniging_id))
            .filter(User::id.eq(user))
            .first_or_fail()
            .await?;
        lock(&target).await?;
        let holds = Passkey::query().filter(Passkey::user_id.eq(target.id)).exists().await?;

        if holds || !holds_passkey {
            Ok(target)
        } else {
            Err(ResetError::NoPasskey.into())
        }
    }

    /// Revokes every passkey of the user, voids the recovery codes, ends the sessions and sends a
    /// new invitation that keeps the role, then records and announces the reset. A handover first
    /// gives the account the new person's name and drops its issuer link, so the issuer account of
    /// the person before signs in no more.
    // NOTE: ASVS 5.0 6.5.6 (a lost factor is revoked), 7.4.1 (the sessions end at the backend),
    // 6.4.6 (the actor never sees or chooses the new credential) and 6.3.7 (the notices).
    async fn carry_out(mut self, actor: &User, mut target: User) -> laravel::Result<Self> {
        if let Some(name) = self.new_name().await? {
            let record = encryption::record("users", target.id, "name");
            update!(target {
                name: encryption::encrypt(target.vereniging_id, &record, name.as_bytes()).await?,
                issuer_subject: None,
                issuer_subject_index: None,
            })
            .await?;
            update!(self { handover_name: None }).await?;
        }
        let revoked = Passkey::query().filter(Passkey::user_id.eq(target.id)).get().await?;
        for passkey in revoked {
            let id = passkey.id;
            passkey.delete().await?;
            AuditRecord::write(Some(actor.id), AuditAction::PasskeyRemoved, id, None).await?;
        }
        db::query!("UPDATE recovery_codes SET used_at = now() WHERE user_id = {target.id} AND used_at IS NULL")
            .update()
            .await?;
        User::end_sessions(actor, target.id).await?;
        let action = if self.handover {
            AuditAction::AccountHandedOver
        } else {
            AuditAction::PasskeysReset
        };
        AuditRecord::write(Some(actor.id), action, self.id, None).await?;
        Invitation::after_reset(actor, target.id).await?;
        Passkey::notify(&target, PasskeyChange::Reset).await?;

        Ok(self)
    }
}
