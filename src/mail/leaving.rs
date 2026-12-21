// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mails about a vereniging that leaves OpenCash and its deletion.

use laravel::mail::Mailable;
use laravel::queue::{Queueable, job};
use laravel::time::civil::Date;
use laravel::url;
use serde_json::Value;

use crate::http::handlers::exports;
use crate::models::{Locale, MailKind, Person, Role, RoleKind, User, UserId, Vereniging, VerenigingId};

/// The e-mail that tells the bestuur and the address of the signup the end date a bestuurslid set.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.leaving-set")]
pub struct LeavingMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    vereniging: String,
    leaves_on: String,
    link: String,
}

impl LeavingMail {
    /// Writes the notice that `vereniging` leaves OpenCash after `leaves_on`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read or the link cannot be made.
    pub fn new(locale: Locale, vereniging: &str, leaves_on: Date) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "leaving_set")?;
        let why = crate::mail::why(&t, "leaving_set")?.replace(":vereniging", vereniging);
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            vereniging: vereniging.to_owned(),
            leaves_on: leaves_on.strftime("%Y-%m-%d").to_string(),
            link: url::route(exports::index, ())?,
        })
    }
}

/// The job that sends [`LeavingMail`] to every current penningmeester and bestuurslid, each in
/// their own language, and to the role address of the signup. It waits on the queue with the
/// vereniging's id and the end date only.
#[derive(Debug, Queueable)]
pub struct LeavingNotice {
    pub vereniging: VerenigingId,
    pub leaves_on: Date,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "vereniging.leaving_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl LeavingNotice {
    async fn handle(self) -> laravel::Result<()> {
        let (people, named, role_address) = bestuur(self.vereniging).await?;
        for (person, locale) in &people {
            if let Some(pending) = MailKind::LeavingSet.to(person).await? {
                pending.send(LeavingMail::new(*locale, &named, self.leaves_on)?).await?;
            }
        }
        if let Some(email) = role_address
            && let Some(pending) = MailKind::LeavingSet.to(email.as_str()).await?
        {
            pending
                .send(LeavingMail::new(Locale::default(), &named, self.leaves_on)?)
                .await?;
        }

        Ok(())
    }
}

/// Reads every current penningmeester and bestuurslid with their language, the vereniging's name
/// and the role address of the signup.
async fn bestuur(vereniging: VerenigingId) -> laravel::Result<(Vec<(Person, Locale)>, String, Option<String>)> {
    vereniging
        .scope(async || {
            let users = Role::holders(vereniging, &RoleKind::BESTUUR).await?;
            let mut people = Vec::with_capacity(users.len());
            for user in &users {
                people.push((user.person().await?, user.language().await?));
            }
            let found = Vereniging::find_or_fail(vereniging).await?;
            let role_address = found.decrypt_role_address().await?;

            Ok((people, found.name, role_address))
        })
        .await
}

/// The e-mail that tells the bestuur and the address of the signup that a bestuurslid withdrew the
/// notice, so the vereniging stays.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.leaving-withdrawn")]
pub struct LeavingWithdrawnMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    vereniging: String,
    by: String,
    link: String,
}

impl LeavingWithdrawnMail {
    /// Writes that `by` withdrew the notice of `vereniging`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read or the link cannot be made.
    pub fn new(locale: Locale, vereniging: &str, by: &str) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "leaving_withdrawn")?;
        let why = crate::mail::why(&t, "leaving_withdrawn")?.replace(":vereniging", vereniging);
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            vereniging: vereniging.to_owned(),
            by: by.to_owned(),
            link: url::route(exports::index, ())?,
        })
    }
}

/// The job that sends [`LeavingWithdrawnMail`] to every current penningmeester and bestuurslid,
/// each in their own language, and to the role address of the signup. It waits on the queue with
/// the ids of the vereniging and of the bestuurslid who withdrew only.
#[derive(Debug, Queueable)]
pub struct LeavingWithdrawnNotice {
    pub vereniging: VerenigingId,
    pub by: UserId,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery).
#[job(name = "vereniging.leaving_withdrawn_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl LeavingWithdrawnNotice {
    async fn handle(self) -> laravel::Result<()> {
        let (people, named, role_address) = bestuur(self.vereniging).await?;
        let by = self
            .vereniging
            .scope(async || User::find_or_fail(self.by).await?.person().await)
            .await?
            .name;
        for (person, locale) in &people {
            if let Some(pending) = MailKind::LeavingWithdrawn.to(person).await? {
                pending.send(LeavingWithdrawnMail::new(*locale, &named, &by)?).await?;
            }
        }
        if let Some(email) = role_address
            && let Some(pending) = MailKind::LeavingWithdrawn.to(email.as_str()).await?
        {
            pending
                .send(LeavingWithdrawnMail::new(Locale::default(), &named, &by)?)
                .await?;
        }

        Ok(())
    }
}

/// The e-mail that tells the bestuur and the address of the signup that the vereniging is deleted,
/// backups included.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.deletion-confirmed")]
pub struct DeletionConfirmedMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    vereniging: String,
}

impl DeletionConfirmedMail {
    /// Writes the confirmation that `vereniging` is deleted, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, vereniging: &str) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "deletion_confirmed")?;
        let why = crate::mail::why(&t, "deletion_confirmed")?.replace(":vereniging", vereniging);
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            vereniging: vereniging.to_owned(),
        })
    }
}
