// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::{Authorizable, policy};
use laravel::db::Builder;
use laravel::errors::Status;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::models::{AuditAction, AuditRecord, User, UserId, VerenigingId};

/// What a user is in the vereniging.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RoleKind {
    Penningmeester,
    Bestuur,
    Kascommissie,
    /// The treasurer-elect, who reads the whole ledger before taking over and changes nothing.
    AspirantPenningmeester,
}

impl RoleKind {
    /// The roles of the bestuur: the penningmeester and the other bestuursleden.
    pub const BESTUUR: [Self; 2] = [Self::Penningmeester, Self::Bestuur];

    /// Tells whether the role is one of the bestuur.
    #[must_use]
    pub const fn is_bestuur(self) -> bool {
        matches!(self, Self::Penningmeester | Self::Bestuur)
    }
}

/// The one role a user holds in the vereniging.
#[model]
pub struct Role {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub user_id: UserId,
    pub kind: RoleKind,
    /// The date the ALV appointed a kascommissie member.
    pub appointed_on: Option<Date>,
    #[default]
    pub may_book: bool,
    /// The bestuurslid who proposed this bestuurslid or aspirant-penningmeester as penningmeester.
    pub proposed_by: Option<UserId>,
    /// When the role was revoked or changed; an ended role is kept and never changes.
    pub ended_at: Option<Timestamp>,
    /// The role of the same user this one changed.
    pub replaces: Option<i64>,
}

/// A role one person can give another. A penningmeester takes two: see
/// [`Role::propose_penningmeester`].
#[derive(Clone, Copy, Debug)]
pub enum Grant {
    Bestuur,
    Kascommissie { appointed_on: Date },
    AspirantPenningmeester,
}

impl Grant {
    /// Returns the kind of role the grant gives.
    pub fn kind(self) -> RoleKind {
        match self {
            Self::Bestuur => RoleKind::Bestuur,
            Self::Kascommissie { .. } => RoleKind::Kascommissie,
            Self::AspirantPenningmeester => RoleKind::AspirantPenningmeester,
        }
    }
}

/// Why a role cannot change.
#[derive(Debug, thiserror::Error, Status)]
pub enum RoleError {
    #[error("the vereniging keeps at least one penningmeester")]
    #[status(422)]
    LastPenningmeester,
}

impl Role {
    /// The fewest people OpenCash asks to hold the penningmeester or a bestuur role, so the books
    /// never depend on one person.
    // NOTE: owner decision on #853 (2026-12-19): a warning, never a block; the penningmeester and,
    // for example, the voorzitter.
    pub const ACTING_PEOPLE: usize = 2;

    /// Tells whether fewer than [`Self::ACTING_PEOPLE`] people hold the penningmeester or a bestuur
    /// role, the roles that act on the books and on the other roles.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn too_few(vereniging: VerenigingId) -> laravel::Result<bool> {
        let acting = Self::current()
            .filter(Self::vereniging_id.eq(vereniging))
            .get()
            .await?
            .into_iter()
            .filter(|role| matches!(role.kind, RoleKind::Penningmeester | RoleKind::Bestuur))
            .count();

        Ok(acting < Self::ACTING_PEOPLE)
    }

    /// The roles in force, without the revoked and changed ones.
    pub fn current() -> Builder<Self> {
        Self::query().filter(Role::ended_at.is_null())
    }

    /// Returns the users of `vereniging` who hold one of `kinds` now.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn holders(vereniging: VerenigingId, kinds: &[RoleKind]) -> laravel::Result<Vec<User>> {
        let holders = Self::current()
            .filter(Role::vereniging_id.eq(vereniging))
            .filter(Role::kind.is_in(kinds.iter().copied()))
            .select_column(Role::user_id);

        User::query()
            .filter(User::vereniging_id.eq(vereniging))
            .filter(User::id.is_in(holders))
            .get()
            .await
    }

    /// Changes the role of a user into another one, which a penningmeester never is: that takes
    /// [`Role::propose_penningmeester`] and a second bestuurslid. The old role stays as a
    /// tombstone that the new one replaces.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` when the user has no role,
    /// and [`RoleError::LastPenningmeester`] when it would leave the vereniging without one.
    pub async fn change(actor: &User, user: UserId, grant: Grant) -> laravel::Result<Self> {
        actor.authorize(RolePolicy::change, ()).await?;
        let old = Self::end(actor, user).await?;
        let role = Self::create_for(actor, user, grant, Some(old.id)).await?;
        AuditRecord::write(Some(actor.id), AuditAction::RoleChanged, role.id, None).await?;

        Ok(role)
    }

    /// Revokes the role of a user, who stays a member without one. The role stays as a
    /// tombstone.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` when the user has no role,
    /// and [`RoleError::LastPenningmeester`] when it would leave the vereniging without one.
    pub async fn revoke(actor: &User, user: UserId) -> laravel::Result<()> {
        actor.authorize(RolePolicy::change, ()).await?;
        let role = Self::end(actor, user).await?;

        AuditRecord::write(Some(actor.id), AuditAction::RoleRevoked, role.id, None).await
    }

    /// Decides whether a bestuurslid may book.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, and a `404` when the user is no bestuurslid.
    pub async fn set_may_book(actor: &User, user: UserId, may_book: bool) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        let mut role = Self::locked(actor, user, Self::current().filter(Role::kind.eq(RoleKind::Bestuur))).await?;
        update!(role { may_book }).await?;
        let action = if may_book {
            AuditAction::BookingAllowed
        } else {
            AuditAction::BookingWithdrawn
        };

        AuditRecord::write(Some(actor.id), action, role.id, None).await
    }

    /// Proposes a bestuurslid or an aspirant-penningmeester as penningmeester, which another
    /// bestuurslid then confirms.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not in the bestuur, and a `404` when the user is neither.
    pub async fn propose_penningmeester(actor: &User, user: UserId) -> laravel::Result<()> {
        actor.authorize(RolePolicy::appoint, ()).await?;
        let mut role = Self::locked(actor, user, Self::candidates()).await?;
        update!(role { proposed_by: actor.id }).await?;

        AuditRecord::write(Some(actor.id), AuditAction::PenningmeesterProposed, role.id, None).await
    }

    /// Makes a proposed bestuurslid or aspirant-penningmeester penningmeester, who may then book.
    /// The old role stays as a tombstone that the new one replaces.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not in the bestuur, and a `404` when nobody else in the
    /// bestuur proposed the user.
    // NOTE: docs/ARCHITECTURE.md 4.5 (owner, 2026-12-16): the bestuur appoints the penningmeester
    // and a second bestuurslid confirms.
    pub async fn confirm_penningmeester(actor: &User, user: UserId) -> laravel::Result<()> {
        actor.authorize(RolePolicy::appoint, ()).await?;
        let proposed = Self::candidates().filter(Role::proposed_by.ne(actor.id));
        let old = Self::locked(actor, user, proposed).await?;

        Self::appoint(actor, old).await
    }

    /// Makes a bestuurslid or aspirant-penningmeester whom a mapped Congressus group proposed
    /// penningmeester; the proposal stands in for the first bestuurslid.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not in the bestuur or is the user, and a `404` when the user
    /// is neither a bestuurslid nor an aspirant-penningmeester.
    // NOTE: decision 1 on #56 (2026-12-19): any other bestuurslid confirms the group's proposal.
    pub async fn appoint_penningmeester(actor: &User, user: UserId) -> laravel::Result<()> {
        actor.authorize(RolePolicy::appoint, ()).await?;
        (actor.id != user).then_some(()).or_abort(403)?;
        let old = Self::locked(actor, user, Self::candidates()).await?;

        Self::appoint(actor, old).await
    }

    /// Ends `old` and gives its user the penningmeester role that replaces it.
    async fn appoint(actor: &User, mut old: Self) -> laravel::Result<()> {
        let user = old.user_id;
        update!(old {
            ended_at: laravel::now().timestamp()
        })
        .await?;
        User::end_sessions(actor, user).await?;
        let role = create!(Role {
            vereniging_id: actor.vereniging_id,
            user_id: user,
            kind: RoleKind::Penningmeester,
            may_book: true,
            replaces: old.id,
        })
        .await?;

        AuditRecord::write(Some(actor.id), AuditAction::PenningmeesterConfirmed, role.id, None).await
    }

    async fn create_for(actor: &User, user: UserId, grant: Grant, replaces: Option<i64>) -> laravel::Result<Self> {
        let appointed_on = match grant {
            Grant::Kascommissie { appointed_on } => Some(appointed_on),
            Grant::Bestuur | Grant::AspirantPenningmeester => None,
        };

        create!(Role {
            vereniging_id: actor.vereniging_id,
            user_id: user,
            kind: grant.kind(),
            appointed_on,
            replaces,
        })
        .await
    }

    /// Ends the current role of `user`, unless it is the vereniging's last penningmeester.
    async fn end(actor: &User, user: UserId) -> laravel::Result<Self> {
        let mut role = Self::locked(actor, user, Self::current()).await?;
        if role.kind == RoleKind::Penningmeester {
            // Locking every penningmeester serialises two who would each end the other.
            let others = Self::current()
                .filter(Role::vereniging_id.eq(actor.vereniging_id))
                .filter(Role::kind.eq(RoleKind::Penningmeester))
                .lock_for_update()
                .get()
                .await?;
            if !Self::may_end(role.kind, others.len()) {
                return Err(RoleError::LastPenningmeester.into());
            }
        }
        update!(role {
            ended_at: laravel::now().timestamp()
        })
        .await?;
        // NOTE: ASVS 5.0 8.3.2: a change to a role applies at once, so no open tab keeps showing
        // what the old role could read; the next sign-in gets the new role (#414).
        User::end_sessions(actor, user).await?;

        Ok(role)
    }

    /// Whether a role of `kind` may end while the vereniging has `penningmeesters`: never the
    /// last penningmeester.
    pub const fn may_end(kind: RoleKind, penningmeesters: usize) -> bool {
        !matches!(kind, RoleKind::Penningmeester) || penningmeesters > 1
    }

    /// The current roles that may be proposed as penningmeester.
    fn candidates() -> Builder<Self> {
        Self::current().filter(Role::kind.is_in([RoleKind::Bestuur, RoleKind::AspirantPenningmeester]))
    }

    /// Locks the role of `user` that `query` finds, or returns a `404`.
    async fn locked(actor: &User, user: UserId, query: Builder<Self>) -> laravel::Result<Self> {
        query
            .filter(Role::vereniging_id.eq(actor.vereniging_id) & Role::user_id.eq(user))
            .lock_for_update()
            .first_or_fail()
            .await
    }
}

/// Who may see and change roles and appoint a penningmeester; [`crate::models::InvitationPolicy`] decides
/// who offers one.
pub struct RolePolicy;

#[policy]
impl RolePolicy {
    /// Allows the penningmeester, the bestuur and the aspirant-penningmeester, who see the
    /// vereniging's settings.
    pub async fn view(user: &User) -> laravel::Result<bool> {
        let role = user.role().await?;

        Ok(role.is_some_and(|role| role.kind != RoleKind::Kascommissie))
    }

    /// Allows only the penningmeester to revoke or change a role (owner, 2026-12-16).
    pub async fn change(user: &User) -> laravel::Result<bool> {
        Ok(user
            .role()
            .await?
            .is_some_and(|role| role.kind == RoleKind::Penningmeester))
    }

    /// Allows the bestuur to propose and confirm a penningmeester.
    pub async fn appoint(user: &User) -> laravel::Result<bool> {
        let role = user.role().await?;

        Ok(role.is_some_and(|role| role.kind.is_bestuur()))
    }
}

/// Who may read and who may write the whole ledger.
pub struct LedgerPolicy;

#[policy]
impl LedgerPolicy {
    /// Allows every role: the bestuur, the kascommissie and the aspirant-penningmeester.
    // NOTE: BW 2:9 lid 2: every bestuurslid answers for the whole; BW 2:48 lid 2: the
    // kascommissie may consult all the books.
    pub async fn view(user: &User) -> laravel::Result<bool> {
        Ok(user.role().await?.is_some())
    }

    /// Allows the penningmeester and each bestuurslid the bestuur let book; a read role never
    /// books, which the database refuses as well.
    pub async fn book(user: &User) -> laravel::Result<bool> {
        Ok(user.role().await?.is_some_and(|role| role.may_book))
    }

    /// Allows the penningmeester, the bestuur and the aspirant-penningmeester to take the full
    /// export of a boekjaar (docs/ARCHITECTURE.md 4.11, "Wie exporteert"); the kascommissie takes
    /// the reports.
    // NOTE: decision on #104 (2026-12-18): the aspirant-penningmeester reads what the penningmeester
    // reads, and the export is a read.
    pub async fn export(user: &User) -> laravel::Result<bool> {
        let role = user.role().await?;

        Ok(role.is_some_and(|role| role.kind != RoleKind::Kascommissie))
    }

    /// Allows the penningmeester alone to change how the books are set up and to write the register
    /// of payments to people.
    // NOTE: owner decision on #101 (2026-12-18): the register holds personal data, so only the
    // penningmeester writes it.
    pub async fn configure(user: &User) -> laravel::Result<bool> {
        Ok(user
            .role()
            .await?
            .is_some_and(|role| role.kind == RoleKind::Penningmeester))
    }
}
