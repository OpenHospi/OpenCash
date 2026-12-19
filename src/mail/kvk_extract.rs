// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mail that tells the OpenCash team a bestuurslid uploaded a signed KvK extract.

use laravel::mail::Mailable;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use serde_json::Value;

use crate::config::admin::AdminDashboard;
use crate::models::{Locale, MailKind, Signup, Vereniging, VerenigingId};

/// The e-mail that tells the OpenCash team a pending vereniging's KvK extract passed, so its
/// application moved up the queue: the name and plaats the admin dashboard shows, nothing else.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.team-kvk-extract")]
pub struct TeamKvkExtractMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    pub vereniging: String,
    city: String,
    link: String,
}

impl TeamKvkExtractMail {
    /// Writes the notice that the extract of `vereniging` from `city` passed, with a `link` to it
    /// in the admin dashboard.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, vereniging: &str, city: &str, link: String) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "team_kvk_extract")?;
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            why: crate::mail::why(&t, "team_kvk_extract")?,
            locale,
            vereniging: vereniging.to_owned(),
            city: city.to_owned(),
            link,
            t,
        })
    }
}

/// The job that sends [`TeamKvkExtractMail`] to the team's address. It waits on the queue with
/// the vereniging's id only and reads the rest when it runs.
#[derive(Debug, Queueable)]
pub struct TeamKvkExtractNotice {
    pub vereniging: VerenigingId,
}

impl TeamKvkExtractNotice {
    /// Queues the notice of a passed extract, when the team's address is set.
    ///
    /// # Errors
    ///
    /// Returns the queue's error.
    pub async fn queue(vereniging: VerenigingId) -> laravel::Result<()> {
        if laravel::config().section::<AdminDashboard>().notify_address().is_none() {
            return Ok(());
        }
        Self { vereniging }.dispatch().await.map(drop)
    }
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery); a
// retry reads again and sends once more, and writes nothing.
#[job(name = "kvk_extract.team_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl TeamKvkExtractNotice {
    async fn handle(self) -> laravel::Result<()> {
        let config = laravel::config();
        let Some(address) = config.section::<AdminDashboard>().notify_address() else {
            return Ok(());
        };
        let id = self.vereniging;
        let (name, signup) = id
            .scope(async || {
                Ok((
                    Vereniging::find_or_fail(id).await?.name,
                    Signup::find_or_fail(id).await?,
                ))
            })
            .await?;
        let link = route!(crate::http::handlers::admin::verenigingen::show, id)?;
        let notice = TeamKvkExtractMail::new(Locale::Nl, &name, &signup.city, link)?;
        match MailKind::TeamKvkExtractNotice.to(address).await? {
            Some(mail) => mail.send(notice).await.map(drop),
            None => Ok(()),
        }
    }
}
