// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mail that tells the penningmeester a Congressus membership behind a confirmed role ended.

use laravel::mail::Mailable;
use laravel::queue::{Queueable, job};
use laravel::url;
use serde_json::Value;

use crate::http::handlers::congressus_roles;
use crate::models::{CongressusRoleProposal, Locale, MailKind, Role, RoleKind, Vereniging, VerenigingId};

/// The e-mail that tells the penningmeester whose membership behind a confirmed role ended.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.congressus-role-ended")]
pub struct EndedMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    names: Vec<String>,
    link: String,
}

impl EndedMail {
    /// Writes the notice of the members in `names` of `vereniging`, shown at `link`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, vereniging: &str, names: Vec<String>, link: String) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "congressus_role_ended")?;
        let why = crate::mail::why(&t, "congressus_role_ended")?.replace(":vereniging", vereniging);

        Ok(Self {
            subject,
            t,
            why,
            locale,
            names,
            link,
        })
    }
}

/// The job that sends [`EndedMail`] to the penningmeester.
///
/// It waits on the queue with ids only; the names are decrypted when it runs, inside the
/// vereniging.
#[derive(Debug, Queueable)]
pub struct RoleEndedNotice {
    pub vereniging: VerenigingId,
    pub proposals: Vec<i64>,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "congressus.role_ended_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl RoleEndedNotice {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let (people, mail) = vereniging
            .scope(async || {
                let ended = CongressusRoleProposal::query()
                    .filter(CongressusRoleProposal::vereniging_id.eq(vereniging))
                    .filter(CongressusRoleProposal::id.is_in(&self.proposals))
                    .get()
                    .await?;
                let mut names = Vec::with_capacity(ended.len());
                for proposal in &ended {
                    names.push(proposal.decrypt_name().await?);
                }
                names.sort_unstable();
                names.dedup();
                let penningmeester = Role::holders(vereniging, &[RoleKind::Penningmeester]).await?;
                let mut people = Vec::with_capacity(penningmeester.len());
                for user in &penningmeester {
                    people.push(user.person().await?);
                }
                let mail = EndedMail::new(
                    Locale::default(),
                    &Vereniging::find_or_fail(vereniging).await?.name,
                    names,
                    url::route(congressus_roles::index, ())?,
                )?;

                Ok((people, mail))
            })
            .await?;

        match MailKind::CongressusRoleEnded(vereniging).to(&people).await? {
            Some(pending) => pending.send(mail).await.map(drop),
            None => Ok(()),
        }
    }
}
