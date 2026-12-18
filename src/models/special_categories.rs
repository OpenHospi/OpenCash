// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Whether membership of a vereniging reveals a special category of personal data, and the ground
//! a bestuurslid records for it before the first invitation leaves (#607).

use laravel::auth::{Authorizable, policy};
use laravel::db;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use super::{AuditAction, AuditRecord, RoleKind, User, UserId, Vereniging, VerenigingId};

/// The ground of AVG art. 9 lid 2 the vereniging relies on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Art9Ground {
    /// A vereniging working in a political, levensbeschouwelijk, religious or trade-union field,
    /// for its (former) members and regular contacts.
    // NOTE: AVG art. 9 lid 2 onder d; UAVG art. 22 lid 2 onder c.
    Vereniging,
    /// The member's explicit consent.
    // NOTE: AVG art. 9 lid 2 onder a and art. 7; UAVG art. 22 lid 2 onder a.
    Consent,
}

/// The vereniging's answer and, once recorded, its ground with who recorded it and when.
#[derive(Debug, Serialize, db::FromRow)]
pub struct SpecialCategories {
    #[db(rename = "special_categories")]
    pub on: bool,
    #[db(rename = "art9_ground")]
    pub ground: Option<Art9Ground>,
    #[db(rename = "art9_recorded_by")]
    pub recorded_by: Option<UserId>,
    #[db(rename = "art9_recorded_at")]
    pub recorded_at: Option<Timestamp>,
}

impl SpecialCategories {
    /// Tells whether invitations wait for the ground.
    #[must_use]
    pub fn invitations_wait(&self) -> bool {
        self.on && self.ground.is_none()
    }
}

impl Vereniging {
    /// Reads the vereniging's answer and its recorded ground.
    ///
    /// # Errors
    ///
    /// Returns a `404` for an unknown vereniging, and the database's error.
    pub async fn art9(id: VerenigingId) -> laravel::Result<SpecialCategories> {
        db::query!(
            "SELECT special_categories, art9_ground, art9_recorded_by, art9_recorded_at
             FROM verenigingen WHERE id = {id}"
        )
        .select_one_as::<SpecialCategories>()
        .await?
        .or_abort(404)
    }

    /// Changes whether membership reveals a special category, for a bestuurslid `actor`.
    ///
    /// # Errors
    ///
    /// Returns a `403` for anyone outside the bestuur, and the database's error.
    pub async fn answer_special_categories(actor: &User, on: bool) -> laravel::Result<()> {
        actor.authorize(SpecialCategoriesPolicy::record, ()).await?;
        let id = actor.vereniging_id;
        db::query!("UPDATE verenigingen SET special_categories = {on} WHERE id = {id}")
            .update()
            .await?;
        AuditRecord::write(Some(actor.id), AuditAction::SpecialCategoriesAnswered, id.into(), None).await?;

        Ok(())
    }

    /// Records the ground the vereniging relies on, with `actor` and now.
    ///
    /// # Errors
    ///
    /// Returns a `403` for anyone outside the bestuur, and the database's error.
    pub async fn record_art9_ground(actor: &User, ground: Art9Ground) -> laravel::Result<()> {
        actor.authorize(SpecialCategoriesPolicy::record, ()).await?;
        let (id, by) = (actor.vereniging_id, actor.id);
        db::query!(
            "UPDATE verenigingen SET art9_ground = {ground}, art9_recorded_by = {by}, art9_recorded_at = now()
             WHERE id = {id}"
        )
        .update()
        .await?;
        AuditRecord::write(Some(actor.id), AuditAction::Art9GroundRecorded, id.into(), None).await?;

        Ok(())
    }
}

/// Who answers the question and records the ground.
pub struct SpecialCategoriesPolicy;

#[policy]
impl SpecialCategoriesPolicy {
    /// Allows the bestuur: the penningmeester and every bestuurslid.
    // NOTE: #607: a bestuurslid records the vereniging's ground, as controller (AVG art. 24).
    pub async fn record(user: &User) -> laravel::Result<bool> {
        let role = user.role().await?;

        Ok(role.is_some_and(|role| matches!(role.kind, RoleKind::Penningmeester | RoleKind::Bestuur)))
    }
}
