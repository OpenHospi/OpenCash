// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The KvK number a vereniging that signed up without one asks for later. It takes effect only when
//! the OpenCash team approves it (`docs/ARCHITECTURE.md` 4.3, #1205).

use laravel::auth::{Authorizable, policy};
use laravel::db;
use laravel::errors::Status;
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::kvk::{KvkAnswer, KvkCheck, KvkNumber};
use crate::mail::VerenigingDetailsNotice;
use crate::models::{AuditAction, AuditRecord, Signup, User, UserId, Vereniging, VerenigingId};

/// What the team decided on a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum KvkNumberDecision {
    Approved,
    Rejected,
}

/// A vereniging's request for its KvK number, with what free.bedrijfsdata.nl said of the number.
/// The database refuses a second open request, a request of a vereniging that has a number and a
/// number another administration holds, and writes the team's decision from the admin's record.
#[model(table = "kvk_number_requests")]
pub struct KvkNumberRequest {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub kvk_number: String,
    pub kvk_check: KvkCheck,
    pub registered_name: Option<String>,
    pub registered_city: Option<String>,
    pub requested_by: UserId,
    #[default]
    pub requested_at: Timestamp,
    pub decision: Option<KvkNumberDecision>,
    /// The team's reason, on a rejection only.
    pub reason: Option<String>,
}

/// Why a number cannot be asked for.
#[derive(Debug, thiserror::Error, Status)]
pub enum KvkNumberRefusal {
    /// free.bedrijfsdata.nl does not know the number.
    #[error("the KvK lookup does not know the number")]
    #[status(422)]
    NotFound,
    /// free.bedrijfsdata.nl did not answer, or answered in a shape the lookup does not read.
    #[error("the KvK lookup did not answer")]
    #[status(422)]
    Unavailable,
    /// Another administration holds the number.
    #[error("another administration holds the KvK number")]
    #[status(422)]
    InUse,
}

impl KvkNumberRefusal {
    /// Returns the key of the message the form shows.
    #[must_use]
    pub const fn message(&self) -> &'static str {
        match self {
            Self::NotFound => "kvkNotFound",
            Self::Unavailable => "kvkUnavailable",
            Self::InUse => "kvkInUse",
        }
    }
}

/// Who may ask for the KvK number: a bestuurslid, while the vereniging has none and no request
/// waits for the team.
pub struct KvkNumberRequestPolicy;

#[policy]
impl KvkNumberRequestPolicy {
    /// Allows a bestuurslid of a vereniging without a KvK number and without an open request.
    // NOTE: decision on #1205 (owner, 2026-12-20): the bestuur adds the number once, only while none
    // is set, and the team approves it.
    pub async fn create(user: &User) -> laravel::Result<bool> {
        if !user.role().await?.is_some_and(|role| role.kind.is_bestuur()) {
            return Ok(false);
        }
        if Vereniging::find_or_fail(user.vereniging_id).await?.kvk_number.is_some() {
            return Ok(false);
        }

        Ok(KvkNumberRequest::open(user.vereniging_id).await?.is_none())
    }
}

impl KvkNumberRequest {
    /// Returns the request of `vereniging` that waits for the team.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn open(vereniging: VerenigingId) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .filter(Self::decision.is_null())
            .first()
            .await
    }

    /// Returns the last request of `vereniging` the team rejected.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn last_rejected(vereniging: VerenigingId) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .filter(Self::decision.eq(KvkNumberDecision::Rejected))
            .order_by(Self::id.desc())
            .first()
            .await
    }

    /// Tells why a number the lookup answered `answer` for cannot be asked for, if it cannot. A
    /// number the lookup knows is asked for whatever its state; the team weighs that state.
    // NOTE: decision on #1205 (owner, 2026-12-20): a number the lookup does not find is refused.
    #[must_use]
    pub fn refusal(answer: &KvkAnswer) -> Option<KvkNumberRefusal> {
        match answer.check {
            KvkCheck::NotFound | KvkCheck::None => Some(KvkNumberRefusal::NotFound),
            KvkCheck::Unavailable | KvkCheck::Unexpected => Some(KvkNumberRefusal::Unavailable),
            KvkCheck::Passed | KvkCheck::Inactive | KvkCheck::OtherType => None,
        }
    }

    /// Asks the team for `number` as `actor`'s vereniging's KvK number, with what the lookup said
    /// of it, an audit record and a mail to the bestuur and the general e-mail address.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may ask, a [`KvkNumberRefusal`] for a number the lookup does
    /// not know or another administration holds, and the database's or the queue's error.
    pub async fn ask(actor: &User, number: &KvkNumber, answer: &KvkAnswer) -> laravel::Result<Self> {
        actor.authorize(KvkNumberRequestPolicy::create, ()).await?;
        let request = db::transaction(async |_| {
            if let Some(refusal) = Self::refusal(answer) {
                return Err(refusal.into());
            }
            if Signup::kvk_number_in_use(number).await? {
                return Err(KvkNumberRefusal::InUse.into());
            }
            let request = create!(KvkNumberRequest {
                kvk_number: number.as_str(),
                kvk_check: answer.check,
                registered_name: answer.name.clone(),
                registered_city: answer.city.clone(),
                requested_by: actor.id,
            })
            .await?;
            AuditRecord::write(Some(actor.id), AuditAction::KvkNumberRequested, request.id, None).await?;
            Ok(request)
        })
        .await?;
        VerenigingDetailsNotice {
            vereniging: actor.vereniging_id,
            actor: actor.id,
            name: false,
            notices: false,
            kvk: true,
        }
        .dispatch()
        .await?;

        Ok(request)
    }
}
