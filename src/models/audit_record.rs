// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::model::{create, model};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::models::{UserId, VerenigingId};

/// What changed. The subject of each action is named with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AuditAction {
    /// A role was given; the subject is the role.
    RoleGranted,
    /// A bestuurslid was proposed as penningmeester; the subject is the role.
    PenningmeesterProposed,
    /// A second bestuurslid confirmed the proposal; the subject is the role.
    PenningmeesterConfirmed,
    /// A bestuurslid may book; the subject is the role.
    BookingAllowed,
    /// A bestuurslid may no longer book; the subject is the role.
    BookingWithdrawn,
    /// The penningmeester closed a boekjaar; the subject is the boekjaar.
    BoekjaarClosed,
    /// The penningmeester opened a closed boekjaar again; the subject is the boekjaar.
    BoekjaarReopened,
    /// The ALV adopted the jaarstukken of a boekjaar; the subject is the boekjaar.
    BoekjaarVastgesteld,
    /// An account was added to the chart; the subject is the account.
    AccountAdded,
    /// An account was renamed, renumbered, moved, linked, enabled or disabled; the subject is the
    /// account.
    AccountChanged,
    /// Every account number got longer; the subject is the vereniging.
    AccountNumbersLengthened,
}

/// One link in a vereniging's audit chain. The database numbers and hashes it on insert and
/// refuses to change or remove it.
#[model]
pub struct AuditRecord {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    /// Who acted: `None` for the operator at the console.
    pub actor_id: Option<UserId>,
    pub action: AuditAction,
    pub subject_id: i64,
}

impl AuditRecord {
    /// Records a change in the current vereniging, in the transaction that makes the change.
    ///
    /// # Errors
    ///
    /// Returns the database's error, which rolls the change back with the record.
    pub async fn write(actor: Option<UserId>, action: AuditAction, subject_id: i64) -> laravel::Result<()> {
        create!(AuditRecord {
            actor_id: actor,
            action,
            subject_id
        })
        .await
        .map(drop)
    }
}
