// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mail that tells the bestuur a bestuurslid changed the vereniging's details.

use laravel::mail::Mailable;
use laravel::queue::{Queueable, job};
use laravel::url;
use serde_json::Value;

use crate::http::handlers::vereniging_details;
use crate::models::{Locale, MailKind, RoleKind, User, UserId, Vereniging, VerenigingId};

/// The e-mail that names who changed which details of the vereniging.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.vereniging-details")]
pub struct VerenigingDetailsMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    actor: String,
    vereniging: String,
    /// The keys of the changed fields in the strings, `name`, `notices` and `kvk`.
    changed: Vec<&'static str>,
    link: String,
}

impl VerenigingDetailsMail {
    /// Writes the notice that `actor` changed the `changed` details of `vereniging`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read or the link cannot be made.
    pub fn new(locale: Locale, actor: &str, vereniging: &str, changed: Vec<&'static str>) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "vereniging_details")?;
        let why = crate::mail::why(&t, "vereniging_details")?.replace(":vereniging", vereniging);
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            actor: actor.to_owned(),
            vereniging: vereniging.to_owned(),
            changed,
            link: url::route(vereniging_details::index, ())?,
        })
    }
}

/// The job that sends [`VerenigingDetailsMail`] to every current penningmeester and bestuurslid, each
/// in their own language, and to the general e-mail address. It waits on the queue with ids only.
#[derive(Debug, Queueable)]
pub struct VerenigingDetailsNotice {
    pub vereniging: VerenigingId,
    pub actor: UserId,
    /// Whether the name changed.
    pub name: bool,
    /// Whether the general e-mail address changed.
    pub notices: bool,
    /// Whether a bestuurslid asked the team for the KvK number.
    pub kvk: bool,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "vereniging.details_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl VerenigingDetailsNotice {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let (recipients, actor, named) = vereniging
            .scope(async || {
                let found = Vereniging::find_or_fail(vereniging).await?;
                let actor = User::query()
                    .filter(User::vereniging_id.eq(vereniging))
                    .filter(User::id.eq(self.actor))
                    .first_or_fail()
                    .await?
                    .person()
                    .await?
                    .name;

                Ok((found.notice_recipients(&RoleKind::BESTUUR).await?, actor, found.name))
            })
            .await?;
        let changed: Vec<&'static str> = [(self.name, "name"), (self.notices, "notices"), (self.kvk, "kvk")]
            .into_iter()
            .filter_map(|(changed, key)| changed.then_some(key))
            .collect();
        for recipient in recipients {
            if let Some(pending) = MailKind::VerenigingDetailsChanged(vereniging)
                .to(recipient.address)
                .await?
            {
                pending
                    .send(VerenigingDetailsMail::new(
                        recipient.locale,
                        &actor,
                        &named,
                        changed.clone(),
                    )?)
                    .await?;
            }
        }

        Ok(())
    }
}
