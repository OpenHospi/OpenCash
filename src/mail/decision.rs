// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mails of the OpenCash team's decision on a signup and its answer to the team.

use laravel::mail::Mailable;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use serde::Deserialize;
use serde_json::Value;

use crate::config::admin::AdminDashboard;
use crate::http::handlers::sign_in;
use crate::models::decision::{DecisionKind, DecisionNotice};
use crate::models::{Locale, MailKind, RoleKind, Vereniging, VerenigingId};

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
                let found = Vereniging::find_or_fail(vereniging).await?;
                let recipients = found.notice_recipients(&RoleKind::BESTUUR).await?;
                let until = found
                    .deletable_from()
                    .filter(|_| notice.kind == DecisionKind::Rejected)
                    .map(|from| from.yesterday())
                    .transpose()?
                    .map(|until| until.strftime("%Y-%m-%d").to_string());

                Ok(Some((notice, recipients, found.name, until)))
            })
            .await?;
        // A vereniging deleted since gets nothing.
        let Some((notice, recipients, named, until)) = found else {
            return Ok(());
        };
        for recipient in recipients {
            if let Some(pending) = MailKind::DecisionNotice.to(recipient.address).await? {
                pending
                    .send(DecisionMail::new(recipient.locale, &named, &notice, until.as_deref())?)
                    .await?;
            }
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
