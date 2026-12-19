// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mail about a vereniging where no role holder signs in.

use laravel::mail::Mailable;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::time::civil::Date;
use serde_json::Value;

use crate::http::handlers::sign_in;
use crate::models::{Locale, MailKind, RoleKind, Vereniging, VerenigingId};

/// The e-mail that tells the bestuur since when nobody with a role signed in at the vereniging, and
/// that its Mollie connection ended and its Congressus sync stopped.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.dormancy")]
pub struct DormancyMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    vereniging: String,
    since: String,
    link: String,
}

impl DormancyMail {
    /// Writes the notice to `vereniging`, where no role holder signed in since `since`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, vereniging: &str, since: Date) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "dormant")?;
        let why = crate::mail::why(&t, "dormant")?.replace(":vereniging", vereniging);
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            vereniging: vereniging.to_owned(),
            since: since.strftime("%Y-%m-%d").to_string(),
            link: route!(sign_in::show)?,
        })
    }
}

/// The job that sends [`DormancyMail`] to every holder of the penningmeester, bestuur and
/// kascommissie roles and to the vereniging's role address, each person in their own language. It
/// waits on the queue with the vereniging's id and the day it counts from.
#[derive(Debug, Queueable)]
pub struct DormancyMailing {
    pub vereniging: VerenigingId,
    pub since: Date,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "vereniging.dormancy_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl DormancyMailing {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let (recipients, named) = vereniging
            .scope(async || {
                let found = Vereniging::find_or_fail(vereniging).await?;
                let recipients = found
                    .notice_recipients(&[RoleKind::Penningmeester, RoleKind::Bestuur, RoleKind::Kascommissie])
                    .await?;
                Ok((recipients, found.name))
            })
            .await?;
        for recipient in recipients {
            if let Some(mail) = MailKind::Dormancy.to(recipient.address).await? {
                mail.send(DormancyMail::new(recipient.locale, &named, self.since)?)
                    .await?;
            }
        }

        Ok(())
    }
}
