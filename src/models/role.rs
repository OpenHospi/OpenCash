// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::auth::{Authorizable, policy};
use laravel::db::Builder;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::models::{AuditAction, AuditRecord, CommissieId, User, UserId, VerenigingId};

/// What a user is in the vereniging or in one commissie.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RoleKind {
    Penningmeester,
    Bestuur,
    Kascommissie,
    CommissiePenningmeester,
    Commissielid,
}

/// A role of a user: at most one in the vereniging, and at most one in each commissie.
#[model]
pub struct Role {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub user_id: UserId,
    pub kind: RoleKind,
    pub commissie_id: Option<CommissieId>,
    /// The date the ALV appointed a kascommissie member.
    pub appointed_on: Option<Date>,
    #[default]
    pub may_book: bool,
    /// The bestuurslid who proposed this bestuurslid as penningmeester.
    pub proposed_by: Option<UserId>,
}

/// A role one person can give another. A penningmeester takes two: see
/// [`Role::propose_penningmeester`].
#[derive(Clone, Copy, Debug)]
pub enum Grant {
    Bestuur,
    Kascommissie { appointed_on: Date },
    CommissiePenningmeester(CommissieId),
    Commissielid(CommissieId),
}

impl Role {
    /// Gives a user a role.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not give roles, and a unique violation when the user
    /// already has a role in the vereniging or that commissie.
    pub async fn grant(actor: &User, user: UserId, grant: Grant) -> laravel::Result<Self> {
        actor.authorize(RolePolicy::grant, ()).await?;
        let (kind, commissie_id, appointed_on) = match grant {
            Grant::Bestuur => (RoleKind::Bestuur, None, None),
            Grant::Kascommissie { appointed_on } => (RoleKind::Kascommissie, None, Some(appointed_on)),
            Grant::CommissiePenningmeester(id) => (RoleKind::CommissiePenningmeester, Some(id), None),
            Grant::Commissielid(id) => (RoleKind::Commissielid, Some(id), None),
        };

        let role = create!(Role {
            vereniging_id: actor.vereniging_id,
            user_id: user,
            kind,
            commissie_id,
            appointed_on,
        })
        .await?;
        AuditRecord::write(Some(actor.id), AuditAction::RoleGranted, role.id, None).await?;

        Ok(role)
    }

    /// Decides whether a bestuurslid may book.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, and a `404` when the user is no bestuurslid.
    pub async fn set_may_book(actor: &User, user: UserId, may_book: bool) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        let mut role = Self::bestuurslid(actor, user, Self::query()).await?;
        update!(role { may_book }).await?;
        let action = if may_book {
            AuditAction::BookingAllowed
        } else {
            AuditAction::BookingWithdrawn
        };

        AuditRecord::write(Some(actor.id), action, role.id, None).await
    }

    /// Proposes a bestuurslid as penningmeester, which another bestuurslid then confirms.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not in the bestuur, and a `404` when the user is not.
    pub async fn propose_penningmeester(actor: &User, user: UserId) -> laravel::Result<()> {
        actor.authorize(RolePolicy::grant, ()).await?;
        let mut role = Self::bestuurslid(actor, user, Self::query()).await?;
        update!(role { proposed_by: actor.id }).await?;

        AuditRecord::write(Some(actor.id), AuditAction::PenningmeesterProposed, role.id, None).await
    }

    /// Makes a proposed bestuurslid penningmeester, who may then book.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not in the bestuur, and a `404` when nobody else in the
    /// bestuur proposed the user.
    pub async fn confirm_penningmeester(actor: &User, user: UserId) -> laravel::Result<()> {
        actor.authorize(RolePolicy::grant, ()).await?;
        let proposed = Self::query().filter(Role::proposed_by.ne(actor.id));
        let mut role = Self::bestuurslid(actor, user, proposed).await?;
        update!(role {
            kind: RoleKind::Penningmeester,
            may_book: true,
            proposed_by: None::<UserId>,
        })
        .await?;

        AuditRecord::write(Some(actor.id), AuditAction::PenningmeesterConfirmed, role.id, None).await
    }

    /// Locks the bestuur role of `user` that `query` finds, or returns a `404`.
    async fn bestuurslid(actor: &User, user: UserId, query: Builder<Self>) -> laravel::Result<Self> {
        query
            .filter(
                Role::vereniging_id.eq(actor.vereniging_id) & Role::user_id.eq(user) & Role::kind.eq(RoleKind::Bestuur),
            )
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)
    }
}

/// Who may give roles.
pub struct RolePolicy;

#[policy]
impl RolePolicy {
    /// Allows the bestuur, which holds every right that [`Grant`] can give.
    pub async fn grant(user: &User) -> laravel::Result<bool> {
        let role = user.vereniging_role().await?;

        Ok(role.is_some_and(|role| matches!(role.kind, RoleKind::Penningmeester | RoleKind::Bestuur)))
    }
}

/// Who may read and who may write the whole ledger.
pub struct LedgerPolicy;

#[policy]
impl LedgerPolicy {
    /// Allows every role in the vereniging itself: the bestuur and the kascommissie.
    // NOTE: BW 2:9 lid 2: every bestuurslid answers for the whole; BW 2:48 lid 2: the
    // kascommissie may consult all the books.
    pub async fn view(user: &User) -> laravel::Result<bool> {
        Ok(user.vereniging_role().await?.is_some())
    }

    /// Allows the penningmeester and each bestuurslid the bestuur let book.
    pub async fn book(user: &User) -> laravel::Result<bool> {
        Ok(user.vereniging_role().await?.is_some_and(|role| role.may_book))
    }
}
