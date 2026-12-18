// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The reset of another user's passkeys, for a person who lost them and has no recovery code: the
//! passkeys are revoked, the sessions end and a new invitation enrols a new passkey.

use laravel::auth::Authorizable;
use laravel::db::{self, Builder};
use laravel::errors::Status;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;

use super::notice::PasskeyChange;
use super::{Passkey, lock};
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
}

impl PasskeyReset {
    /// The days a proposal waits for a second bestuurslid before it expires.
    // NOTE: decision on #443 (2026-12-18).
    pub const LIFETIME_DAYS: i64 = 7;

    /// Resets the passkeys of another user of the actor's vereniging, or, when that user is a
    /// penningmeester, proposes the reset for a second bestuurslid to confirm.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not reset this user, a `404` when the user is not in the
    /// vereniging, [`ResetError::Own`] for the actor's own account and [`ResetError::NoPasskey`]
    /// for a user without a passkey.
    // NOTE: decision on #443 (2026-12-17): the penningmeester resets another person; the
    // penningmeester's own reset takes a bestuurslid and a second one, as appointing one does.
    pub async fn start(actor: &User, user: UserId) -> laravel::Result<Self> {
        actor.authorize(RolePolicy::appoint, ()).await?;
        let target = Self::target(actor, user).await?;
        let penningmeester = target
            .role()
            .await?
            .is_some_and(|role| role.kind == RoleKind::Penningmeester);
        if !penningmeester {
            actor.authorize(RolePolicy::change, ()).await?;
        }
        let now = laravel::now().timestamp();
        if !penningmeester {
            let reset = create!(PasskeyReset {
                user_id: user,
                proposed_by: actor.id,
                proposed_at: now,
                confirmed_by: actor.id,
                confirmed_at: now,
            })
            .await?;
            return reset.carry_out(actor, &target).await;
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
        let reset = create!(PasskeyReset {
            user_id: user,
            proposed_by: actor.id,
            proposed_at: now,
        })
        .await?;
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
        let target = Self::target(actor, user).await?;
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

        reset.carry_out(actor, &target).await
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
        update!(self { expired_at: at }).await?;
        AuditRecord::write(None, AuditAction::PasskeyResetExpired, self.id, None).await
    }

    /// Finds another user of the actor's vereniging who holds a passkey, and locks the user's row
    /// so the passkeys change one at a time.
    async fn target(actor: &User, user: UserId) -> laravel::Result<User> {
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

        if holds {
            Ok(target)
        } else {
            Err(ResetError::NoPasskey.into())
        }
    }

    /// Revokes every passkey of the user, voids the recovery codes, ends the sessions and sends a
    /// new invitation that keeps the role, then records and announces the reset.
    // NOTE: ASVS 5.0 6.5.6 (a lost factor is revoked), 7.4.1 (the sessions end at the backend),
    // 6.4.6 (the actor never sees or chooses the new credential) and 6.3.7 (the notices).
    async fn carry_out(self, actor: &User, target: &User) -> laravel::Result<Self> {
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
        AuditRecord::write(Some(actor.id), AuditAction::PasskeysReset, self.id, None).await?;
        Invitation::after_reset(actor, target.id).await?;
        Passkey::notify(target, PasskeyChange::Reset).await?;

        Ok(self)
    }
}
