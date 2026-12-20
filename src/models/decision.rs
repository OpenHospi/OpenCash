// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The decisions of the OpenCash team on a vereniging, as the vereniging hears them: a suspension
//! and its lift (verwerkersovereenkomst artikel 15 lid 8), and on a signup the approval, a question
//! the penningmeester answers in the app, or the rejection (`docs/ARCHITECTURE.md` 4.1 and 4.3).

use laravel::db;
use laravel::errors::Status;
use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::config::admin::AdminDashboard;
use crate::mail::{DecisionMailing, TeamAnswerNotice};
use crate::models::{LedgerPolicy, User, VerenigingId, today};

/// Why a suspended vereniging refuses a change.
#[derive(Debug, thiserror::Error, Status)]
pub enum SuspensionError {
    #[error("the stichting suspended the vereniging, so it reads only")]
    #[status(403)]
    Suspended,
}

/// What the team decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DecisionKind {
    Suspended,
    SuspensionLifted,
    Approved,
    Question,
    Rejected,
    /// The team rejected the vereniging's logo; the reason is the team's own text.
    LogoRejected,
    /// The team approved the KvK number the vereniging asked for.
    KvkApproved,
    /// The team rejected the KvK number the vereniging asked for; the reason is the team's own text.
    KvkRejected,
}

impl DecisionKind {
    /// Returns the key of its strings in `lang/<locale>/mail.json`.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Suspended => "suspended",
            Self::SuspensionLifted => "suspension_lifted",
            Self::Approved => "approved",
            Self::Question => "question",
            Self::Rejected => "rejected",
            Self::LogoRejected => "logo_rejected",
            Self::KvkApproved => "kvk_approved",
            Self::KvkRejected => "kvk_rejected",
        }
    }
}

/// A decision of the team with what it said: the reason of a suspension or its lift, the question,
/// or the code and note of a rejection. The database writes it beside the admin's record.
#[model(table = "decision_notices")]
pub struct DecisionNotice {
    pub id: i64,
    pub vereniging_id: VerenigingId,
    pub kind: DecisionKind,
    pub reason: Option<String>,
    pub note: Option<String>,
    pub answer: Option<String>,
    pub answered_at: Option<Timestamp>,
    pub dispatched: bool,
}

impl DecisionNotice {
    /// Returns the last decision of `kind` on `vereniging`, read in its scope.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn last(vereniging: VerenigingId, kind: DecisionKind) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .filter(Self::kind.eq(kind))
            .order_by(Self::id.desc())
            .first()
            .await
    }

    /// Stores `actor`'s answer to `question` of their vereniging and tells the team. Returns whether
    /// the question was still open.
    ///
    /// # Errors
    ///
    /// Returns a 403 for anyone but the penningmeester, or the database's or the queue's error.
    pub async fn store_answer(actor: &User, question: i64, answer: &str) -> laravel::Result<bool> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let answered = db::query!(
            "UPDATE decision_notices SET answer = {answer}, answered_at = now()
              WHERE id = {question} AND vereniging_id = {vereniging} AND kind = 'question' AND answer IS NULL"
        )
        .statement()
        .await?
        .rows_affected();
        if answered == 0 {
            return Ok(false);
        }
        if laravel::config().section::<AdminDashboard>().notify_address().is_some() {
            TeamAnswerNotice { vereniging }.dispatch().await?;
        }

        Ok(true)
    }
}

/// Queues the mail of every decision not yet handed on, each once.
///
/// # Errors
///
/// Returns the database's or the queue's error; a later run hands on what failed.
pub async fn send_due() -> laravel::Result<()> {
    let due = db::query!("SELECT notice_id, vereniging_id FROM decision_notices_due()")
        .select_as::<(i64, VerenigingId)>()
        .await?;
    for (notice, vereniging) in due {
        DecisionMailing { notice, vereniging }.dispatch().await?;
        vereniging
            .scope(async || {
                db::query!("UPDATE decision_notices SET dispatched = true WHERE id = {notice}")
                    .statement()
                    .await
                    .map(drop)
            })
            .await?;
    }

    Ok(())
}

/// Erases the reason and note of every rejection decided 12 months ago or longer, counted in Dutch
/// calendar days.
///
/// # Errors
///
/// Fails when the database refuses the erase.
// NOTE: AVG art. 5 lid 1 onder e; docs/ARCHITECTURE.md 4.3: the decision on a rejected signup goes
// after at most 12 months, also for a vereniging a preservation order keeps.
pub async fn erase_rejection_reasons() -> laravel::Result<()> {
    let first_kept = today()?
        .checked_sub(12.months())?
        .checked_add(1.day())?
        .in_tz("Europe/Amsterdam")?
        .timestamp();
    db::query!("SELECT erase_rejection_reasons({first_kept})")
        .statement()
        .await?;

    Ok(())
}
