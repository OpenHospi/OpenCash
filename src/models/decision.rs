// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The decisions of the OpenCash team on a vereniging, as the vereniging hears them: a suspension
//! and its lift (verwerkersovereenkomst artikel 15 lid 8), and on a signup the approval, a question
//! the penningmeester answers in the app, or the rejection (`docs/ARCHITECTURE.md` 4.1 and 4.3).

use laravel::db;
use laravel::errors::Status;
use laravel::mail::Mailable;
use laravel::model::model;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::admin::AdminDashboard;
use crate::http::handlers::language::Locale;
use crate::http::handlers::sign_in;
use crate::models::{LedgerPolicy, MailKind, Role, RoleKind, User, Vereniging, VerenigingId, today};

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
}

impl DecisionKind {
    /// Returns the key of its strings in `lang/<locale>/mail.json`.
    const fn key(self) -> &'static str {
        match self {
            Self::Suspended => "suspended",
            Self::SuspensionLifted => "suspension_lifted",
            Self::Approved => "approved",
            Self::Question => "question",
            Self::Rejected => "rejected",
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

/// The e-mail that tells the bestuur what the team decided, and why.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.decision")]
pub struct DecisionMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    kind: &'static str,
    vereniging: String,
    reason: Option<String>,
    note: Option<String>,
    until: Option<String>,
    link: String,
}

impl DecisionMail {
    /// Writes the notice of a decision on `vereniging` in `locale`; `until` is the last day a
    /// rejected vereniging reads its administration.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read or lack the rejection's reason.
    pub fn new(
        locale: Locale,
        vereniging: &str,
        notice: &DecisionNotice,
        until: Option<&str>,
    ) -> laravel::Result<Self> {
        let kind = notice.kind.key();
        let (t, subject) = crate::mail::strings(locale, kind)?;
        let why = crate::mail::why(&t, kind)?.replace(":vereniging", vereniging);
        let reason = match (notice.kind, notice.reason.as_deref()) {
            (DecisionKind::Rejected, Some(code)) => Some(String::deserialize(&t["rejected"]["reasons"][code])?),
            (_, reason) => reason.map(str::to_owned),
        };
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            kind,
            vereniging: vereniging.to_owned(),
            reason,
            note: notice.note.clone(),
            until: until.map(str::to_owned),
            link: route!(sign_in::show)?,
        })
    }
}

/// The job that sends [`DecisionMail`] to every holder of the penningmeester and bestuur roles and
/// to the vereniging's role address, each person in their own language. It waits on the queue with
/// the notice's id and the vereniging's id only.
#[derive(Debug, Queueable)]
pub struct DecisionMailing {
    pub notice: i64,
    pub vereniging: VerenigingId,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "vereniging.decision_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl DecisionMailing {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let found = vereniging
            .scope(async || {
                let Some(notice) = DecisionNotice::find(self.notice).await? else {
                    return Ok(None);
                };
                let holders = Role::current()
                    .filter(Role::vereniging_id.eq(vereniging))
                    .filter(Role::kind.is_in([RoleKind::Penningmeester, RoleKind::Bestuur]))
                    .select_column(Role::user_id);
                let users = User::query()
                    .filter(User::vereniging_id.eq(vereniging))
                    .filter(User::id.is_in(holders))
                    .get()
                    .await?;
                let mut people = Vec::with_capacity(users.len());
                for user in &users {
                    people.push((user.person().await?, user.language().await?));
                }
                let found = Vereniging::find_or_fail(vereniging).await?;
                let role_address = found.decrypt_role_address().await?;
                let until = found
                    .deletable_from()
                    .filter(|_| notice.kind == DecisionKind::Rejected)
                    .map(|from| from.yesterday())
                    .transpose()?
                    .map(|until| until.strftime("%Y-%m-%d").to_string());

                Ok(Some((notice, people, found.name, role_address, until)))
            })
            .await?;
        // A vereniging deleted since gets nothing.
        let Some((notice, people, named, role_address, until)) = found else {
            return Ok(());
        };
        for (person, locale) in &people {
            if let Some(pending) = MailKind::DecisionNotice.to(person).await? {
                pending
                    .send(DecisionMail::new(*locale, &named, &notice, until.as_deref())?)
                    .await?;
            }
        }
        if let Some(email) = role_address
            && let Some(pending) = MailKind::DecisionNotice.to(email.as_str()).await?
        {
            pending
                .send(DecisionMail::new(Locale::default(), &named, &notice, until.as_deref())?)
                .await?;
        }

        Ok(())
    }
}

/// The e-mail that tells the OpenCash team a vereniging answered its question: the name and a link
/// to the vereniging in the admin dashboard, nothing of the answer or of a person.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.team-answer")]
pub struct TeamAnswerMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    pub vereniging: String,
    link: String,
}

impl TeamAnswerMail {
    /// Writes the notice that `vereniging` answered, with a `link` to it in the admin dashboard.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, vereniging: &str, link: String) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "team_answer")?;
        let why = crate::mail::why(&t, "team_answer")?;
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            vereniging: vereniging.to_owned(),
            link,
        })
    }
}

/// The job that sends [`TeamAnswerMail`] to the team's address, with the vereniging's id only.
#[derive(Debug, Queueable)]
pub struct TeamAnswerNotice {
    pub vereniging: VerenigingId,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery).
#[job(name = "signup.team_answer", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl TeamAnswerNotice {
    async fn handle(self) -> laravel::Result<()> {
        let config = laravel::config();
        let Some(address) = config.section::<AdminDashboard>().notify_address() else {
            return Ok(());
        };
        let id = self.vereniging;
        let Some(name) = id
            .scope(async || Ok(Vereniging::find(id).await?.map(|found| found.name)))
            .await?
        else {
            return Ok(());
        };
        let link = route!(crate::http::handlers::admin::verenigingen::show, id)?;
        let Some(pending) = MailKind::TeamAnswerNotice.to(address).await? else {
            return Ok(());
        };
        pending
            .send(TeamAnswerMail::new(Locale::Nl, &name, link)?)
            .await
            .map(drop)
    }
}
