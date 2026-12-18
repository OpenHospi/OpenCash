// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mail that tells a member a declaratie was submitted in their name.

use laravel::mail::{self, Mailable};
use laravel::queue::{Queueable, job};
use serde_json::Value;

use super::{Declaratie, DeclaratieId};
use crate::http::handlers::language::Locale;
use crate::models::{User, Vereniging, VerenigingId};

/// The e-mail to the submitter of a declaratie, without its amount.
// NOTE: docs/ARCHITECTURE.md 4.4 (owner, 2026-12-15): a member gets an e-mail for every submitted
// declaratie, so one submitted from a taken-over session does not go unseen.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.declaratie-submitted")]
pub struct DeclaratieMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    description: String,
    vereniging: String,
}

impl DeclaratieMail {
    /// Writes the e-mail about the declaratie `description` in `vereniging`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, description: &str, vereniging: &str) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "declaratie_submitted")?;
        let why = crate::mail::why(&t, "declaratie_submitted")?.replace(":vereniging", vereniging);
        Ok(Self {
            subject,
            t,
            why,
            locale,
            description: description.to_owned(),
            vereniging: vereniging.to_owned(),
        })
    }
}

/// The job that sends [`DeclaratieMail`] to the submitter, in the submitter's language. It waits
/// on the queue with ids only.
#[derive(Debug, Queueable)]
pub struct DeclaratieNotice {
    pub vereniging: VerenigingId,
    pub declaratie: DeclaratieId,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "declaratie.notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl DeclaratieNotice {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let (person, notice) = vereniging
            .scope(async || {
                let declaratie = Declaratie::query()
                    .filter(Declaratie::vereniging_id.eq(vereniging) & Declaratie::id.eq(self.declaratie))
                    .first_or_fail()
                    .await?;
                let submitter = User::query()
                    .filter(User::vereniging_id.eq(vereniging) & User::id.eq(declaratie.submitted_by))
                    .first_or_fail()
                    .await?;
                let notice = DeclaratieMail::new(
                    submitter.language().await?,
                    &declaratie.decrypt_description().await?,
                    &Vereniging::find_or_fail(vereniging).await?.name,
                )?;

                Ok((submitter.person().await?, notice))
            })
            .await?;

        mail::to(&person).send(notice).await.map(drop)
    }
}
