// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The bestuurswissel: the penningmeester records it with the date of the ALV, and OpenCash
//! reminds the vereniging to keep two people who can act on the books.

use laravel::auth::Authorizable;
use laravel::model::{create, model};
use laravel::time::Timestamp;
use laravel::time::civil::Date;

use crate::models::{AuditAction, AuditRecord, Role, RoleKind, RolePolicy, User, UserId, VerenigingId};

/// A bestuurswissel the penningmeester recorded.
#[model]
pub struct Bestuurswissel {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub alv_on: Date,
    pub recorded_by: UserId,
    #[default]
    pub recorded_at: Timestamp,
}

impl Bestuurswissel {
    /// The fewest people OpenCash asks to hold the penningmeester or a bestuur role, so the books
    /// never depend on one person.
    // NOTE: owner decision on #853 (2026-12-19): a warning, never a block; the penningmeester and,
    // for example, the voorzitter.
    pub const PEOPLE: usize = 2;

    /// Records a bestuurswissel at the ALV of `alv_on`.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and the database's error.
    pub async fn record(actor: &User, alv_on: Date) -> laravel::Result<Self> {
        actor.authorize(RolePolicy::change, ()).await?;
        let wissel = create!(Bestuurswissel {
            alv_on,
            recorded_by: actor.id,
        })
        .await?;
        AuditRecord::write(Some(actor.id), AuditAction::BestuurswisselRecorded, wissel.id, None).await?;

        Ok(wissel)
    }

    /// Returns the latest bestuurswissel of the vereniging, if any.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn latest(vereniging: VerenigingId) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .order_by(Self::alv_on.desc())
            .order_by(Self::id.desc())
            .first()
            .await
    }

    /// Tells whether fewer than [`Self::PEOPLE`] people hold the penningmeester or a bestuur role,
    /// the roles that act on the books and on the other roles.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn too_few(vereniging: VerenigingId) -> laravel::Result<bool> {
        let acting = Role::current()
            .filter(Role::vereniging_id.eq(vereniging))
            .get()
            .await?
            .into_iter()
            .filter(|role| matches!(role.kind, RoleKind::Penningmeester | RoleKind::Bestuur))
            .count();

        Ok(acting < Self::PEOPLE)
    }
}
