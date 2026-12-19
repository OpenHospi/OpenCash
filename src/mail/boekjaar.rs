// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mail that tells the bestuur a closed boekjaar was reopened.

use laravel::mail::Mailable;
use laravel::queue::{Queueable, job};
use laravel::time::civil::Date;
use laravel::url;
use serde_json::Value;

use crate::http::handlers::boekjaren;
use crate::models::{
    Boekjaar, Locale, MailKind, Reopening, ReopeningId, Role, RoleKind, User, Vereniging, VerenigingId,
};

/// The e-mail that tells the bestuur who reopened a boekjaar, and why, with a link to the boekjaren.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.boekjaar-reopened")]
pub struct ReopenedMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    starts_on: String,
    ends_on: String,
    actor: String,
    reason: String,
    link: String,
}

/// What a [`ReopenedMail`] says: in which vereniging, which boekjaar, by whom and why.
pub struct Reopened<'a> {
    pub vereniging: &'a str,
    pub starts_on: Date,
    pub ends_on: Date,
    pub actor: &'a str,
    pub reason: String,
}

impl ReopenedMail {
    /// Writes the notice of `reopened`, shown at `link`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, reopened: Reopened<'_>, link: String) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "boekjaar_reopened")?;
        let why = crate::mail::why(&t, "boekjaar_reopened")?.replace(":vereniging", reopened.vereniging);
        let (starts_on, ends_on) = (reopened.starts_on.to_string(), reopened.ends_on.to_string());
        Ok(Self {
            subject: subject.replace(":from", &starts_on).replace(":to", &ends_on),
            t,
            why,
            locale,
            starts_on,
            ends_on,
            actor: reopened.actor.to_owned(),
            reason: reopened.reason,
            link,
        })
    }
}

/// The job that sends [`ReopenedMail`] to the bestuur.
///
/// It waits on the queue with ids only; the reason and the recipients are read and decrypted when
/// it runs, inside the vereniging.
#[derive(Debug, Queueable)]
pub struct ReopenedNotice {
    pub vereniging: VerenigingId,
    pub reopening: ReopeningId,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "boekjaar.reopened_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl ReopenedNotice {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let (people, notice) = vereniging
            .scope(async || {
                let reopening = Reopening::query()
                    .filter(Reopening::vereniging_id.eq(vereniging))
                    .filter(Reopening::id.eq(self.reopening))
                    .first_or_fail()
                    .await?;
                let boekjaar = Boekjaar::query()
                    .filter(Boekjaar::vereniging_id.eq(vereniging))
                    .filter(Boekjaar::id.eq(reopening.boekjaar_id))
                    .first_or_fail()
                    .await?;
                let actor = User::query()
                    .filter(User::vereniging_id.eq(vereniging))
                    .filter(User::id.eq(reopening.reopened_by))
                    .first_or_fail()
                    .await?;
                let reason = reopening.decrypt_reason().await?;
                let bestuur = Role::holders(vereniging, &RoleKind::BESTUUR).await?;
                let mut people = Vec::with_capacity(bestuur.len());
                for user in &bestuur {
                    people.push(user.person().await?);
                }
                let notice = ReopenedMail::new(
                    Locale::default(),
                    Reopened {
                        vereniging: &Vereniging::find_or_fail(vereniging).await?.name,
                        starts_on: boekjaar.starts_on,
                        ends_on: boekjaar.ends_on,
                        actor: &actor.person().await?.name,
                        reason,
                    },
                    url::route(boekjaren::index, ())?,
                )?;

                Ok((people, notice))
            })
            .await?;

        match MailKind::BoekjaarReopened(vereniging).to(&people).await? {
            Some(mail) => mail.send(notice).await.map(drop),
            None => Ok(()),
        }
    }
}
