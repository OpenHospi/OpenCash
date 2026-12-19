// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mail that tells a member a declaratie was submitted in their name.

use laravel::mail::Mailable;
use laravel::queue::{Queueable, job};
use laravel::url;
use serde_json::Value;

use super::{Declaratie, DeclaratieId};
use crate::http::handlers::declaraties;
use crate::http::handlers::language::Locale;
use crate::http::handlers::reports::export::money;
use crate::models::{MailKind, User, Vereniging, VerenigingId};

/// The e-mail to the submitter of a declaratie, with its amount, its description and a link to it.
// NOTE: docs/ARCHITECTURE.md 4.4 (owner, 2026-12-15): a member gets an e-mail for every submitted
// declaratie, so one submitted from a taken-over session does not go unseen.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.declaratie-submitted")]
pub struct DeclaratieMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    vereniging: String,
    amount: String,
    description: String,
    link: String,
}

impl DeclaratieMail {
    /// Writes the e-mail about the declaratie `description` of `cents` in `vereniging`, at `link`, in
    /// `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, vereniging: &str, cents: i64, description: &str, link: String) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "declaratie_submitted")?;
        let why = crate::mail::why(&t, "declaratie_submitted")?.replace(":vereniging", vereniging);
        Ok(Self {
            subject,
            t,
            why,
            locale,
            vereniging: vereniging.to_owned(),
            amount: money(cents, locale),
            description: description.to_owned(),
            link,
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
                    &Vereniging::find_or_fail(vereniging).await?.name,
                    declaratie.cents,
                    &declaratie.decrypt_description().await?,
                    url::route(declaraties::show, declaratie.id)?,
                )?;

                Ok((submitter.person().await?, notice))
            })
            .await?;

        match MailKind::DeclaratieSubmitted(vereniging).to(&person).await? {
            Some(mail) => mail.send(notice).await.map(drop),
            None => Ok(()),
        }
    }
}
