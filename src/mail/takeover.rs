// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mails of a request to take an administration over.

use laravel::mail::Mailable;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::url;
use serde_json::Value;

use crate::config::admin::AdminDashboard;
use crate::http::handlers::home;
use crate::models::{BoardRole, Locale, MailKind, Role, TakeoverRequest, User, Vereniging, VerenigingId};

/// The e-mail that tells a role holder someone asks to take the administration over, with who,
/// the place in the bestuur they claim and the last day to object.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.takeover-requested")]
pub struct TakeoverRequestedMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    vereniging: String,
    applicant: String,
    board_role: BoardRole,
    until: String,
    link: String,
}

impl TakeoverRequestedMail {
    /// Writes the e-mail about `request` of `applicant` in `vereniging`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read or the date does not fit.
    pub fn new(locale: Locale, vereniging: &str, applicant: &str, request: &TakeoverRequest) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "takeover_requested")?;
        let why = crate::mail::why(&t, "takeover_requested")?.replace(":vereniging", vereniging);
        let until = request
            .objections_end()?
            .in_tz("Europe/Amsterdam")?
            .strftime("%Y-%m-%d %H:%M")
            .to_string();
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            vereniging: vereniging.to_owned(),
            applicant: applicant.to_owned(),
            board_role: request.board_role,
            until,
            link: url::route(home::show, ())?,
        })
    }
}

/// The e-mail that tells the applicant a role holder objected, so the request stopped.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.takeover-objected")]
pub struct TakeoverObjectedMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    vereniging: String,
}

impl TakeoverObjectedMail {
    /// Writes the e-mail about the stopped request for `vereniging`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, vereniging: &str) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "takeover_objected")?;
        let why = crate::mail::why(&t, "takeover_objected")?;
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            vereniging: vereniging.to_owned(),
        })
    }
}

/// The job that sends [`TakeoverRequestedMail`] to every holder of a role and to the role address
/// of the signup, each person in their own language. It waits on the queue with ids only.
#[derive(Debug, Queueable)]
pub struct TakeoverMailing {
    pub vereniging: VerenigingId,
    pub request: i64,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "takeover.requested_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl TakeoverMailing {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let mails = vereniging
            .scope(async || {
                let request = TakeoverRequest::query()
                    .filter(TakeoverRequest::vereniging_id.eq(vereniging) & TakeoverRequest::id.eq(self.request))
                    .first_or_fail()
                    .await?;
                // A request that ended before the queue got to it tells nobody.
                let Some(applicant) = request.applicant().await? else {
                    return Ok(Vec::new());
                };
                let found = Vereniging::find_or_fail(vereniging).await?;
                let holders = Role::current()
                    .filter(Role::vereniging_id.eq(vereniging))
                    .select_column(Role::user_id);
                let users = User::query()
                    .filter(User::vereniging_id.eq(vereniging) & User::id.is_in(holders))
                    .get()
                    .await?;
                let mut mails = Vec::with_capacity(users.len() + 1);
                for user in &users {
                    let mail =
                        TakeoverRequestedMail::new(user.language().await?, &found.name, &applicant.name, &request)?;
                    mails.push((user.person().await?.email, mail));
                }
                // NOTE: decision on #557: every role holder hears of it at once, and the role
                // address of the signup too, which may outlast the bestuur that set it.
                if let Some(email) = found.decrypt_role_address().await? {
                    let mail = TakeoverRequestedMail::new(Locale::default(), &found.name, &applicant.name, &request)?;
                    mails.push((email, mail));
                }

                Ok(mails)
            })
            .await?;
        for (email, mail) in mails {
            if let Some(pending) = MailKind::TakeoverRequested.to(email.as_str()).await? {
                pending.send(mail).await?;
            }
        }

        Ok(())
    }
}

/// The e-mail that tells the OpenCash team a takeover request waits: the name the admin dashboard
/// shows and a link to it, nothing of the applicant.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.team-takeover")]
pub struct TeamTakeoverMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    pub vereniging: String,
    link: String,
}

impl TeamTakeoverMail {
    /// Writes the notice of a request to take `vereniging` over, with a `link` to it in the admin
    /// dashboard.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, vereniging: &str, link: String) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "team_takeover")?;
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            why: crate::mail::why(&t, "team_takeover")?,
            locale,
            vereniging: vereniging.to_owned(),
            link,
            t,
        })
    }
}

/// The job that sends [`TeamTakeoverMail`] to the team's address. It waits on the queue with the
/// vereniging's id only.
#[derive(Debug, Queueable)]
pub struct TeamTakeoverNotice {
    pub vereniging: VerenigingId,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery); a
// retry reads again and sends once more, and writes nothing.
#[job(name = "takeover.team_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl TeamTakeoverNotice {
    async fn handle(self) -> laravel::Result<()> {
        let config = laravel::config();
        let Some(address) = config.section::<AdminDashboard>().notify_address() else {
            return Ok(());
        };
        let id = self.vereniging;
        let name = id.scope(async || Ok(Vereniging::find_or_fail(id).await?.name)).await?;
        let link = route!(crate::http::handlers::admin::verenigingen::show, id)?;
        let notice = TeamTakeoverMail::new(Locale::Nl, &name, link)?;
        match MailKind::TeamTakeoverNotice.to(address).await? {
            Some(mail) => mail.send(notice).await.map(drop),
            None => Ok(()),
        }
    }
}
