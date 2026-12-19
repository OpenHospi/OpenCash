// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The watch over the mapped Congressus groups of a vereniging (#56): it proposes the roles of new
//! memberships and tells the penningmeester when a membership behind a confirmed role ended. It
//! runs daily and whenever a signed webhook call says something changed.

use laravel::db;
use laravel::mail::Mailable;
use laravel::queue::{Queueable, job};
use laravel::url;
use serde_json::Value;

use crate::http::handlers::congressus_roles;
use crate::http::handlers::language::Locale;
use crate::models::{
    CongressusKey, CongressusRoleMapping, CongressusRoleProposal, CongressusWebhook, MailKind, Role, RoleKind,
    Vereniging, VerenigingId, today,
};

/// The job that watches one vereniging's mapped groups. It waits on the queue with the
/// vereniging's id only.
#[derive(Debug, Queueable)]
pub struct CongressusRoleWatch {
    pub vereniging: VerenigingId,
}

impl CongressusRoleWatch {
    /// Queues the watch of every approved vereniging with a Congressus key that has not reached
    /// its read-only days.
    ///
    /// # Errors
    ///
    /// Returns the database's or the queue's error.
    pub async fn dispatch_all() -> laravel::Result<()> {
        let today = today()?;
        let due = db::query!("SELECT verenigingen_with_congressus_key({today})")
            .select_as::<VerenigingId>()
            .await?;
        for vereniging in due {
            Self { vereniging }.dispatch().await?;
        }

        Ok(())
    }

    /// Registers the webhooks, proposes the roles of running memberships and records every
    /// membership behind a confirmed role that ended, with one mail to the penningmeester.
    ///
    /// # Errors
    ///
    /// Returns a [`crate::congressus::CongressusError`] when Congressus does not answer, a
    /// [`crate::encryption::KeyError`], and the database's or the mailer's error.
    pub async fn run(vereniging: VerenigingId) -> laravel::Result<()> {
        let Some((congressus, mappings)) = vereniging
            .scope(async || {
                let Some(key) = CongressusKey::of(vereniging).await? else {
                    return Ok(None);
                };
                // NOTE: docs/ARCHITECTURE.md 4.11 ("Inactief"): a dormant vereniging has its
                // koppelingen off.
                if Vereniging::find_or_fail(vereniging).await?.is_dormant()? {
                    return Ok(None);
                }
                let mappings = CongressusRoleMapping::query()
                    .filter(CongressusRoleMapping::vereniging_id.eq(vereniging))
                    .order_by(CongressusRoleMapping::id)
                    .get()
                    .await?;
                Ok(Some((key.api().await?, mappings)))
            })
            .await?
        else {
            return Ok(());
        };
        if mappings.is_empty() {
            return Ok(());
        }
        // NOTE: docs/ARCHITECTURE.md 4.4: the daily watch reads Congressus itself, so a webhook
        // Congressus refuses only delays the news; the next run registers it again.
        if let Err(error) = CongressusWebhook::register(vereniging, &congressus).await {
            tracing::warn!(vereniging = %vereniging, error = %error, "a Congressus webhook registration failed");
        }
        let today = today()?;
        let mut ended = Vec::new();
        for mapping in &mappings {
            let memberships = mapping.memberships(&congressus).await?;
            vereniging
                .scope(async || {
                    CongressusRoleProposal::propose(&congressus, mapping, &memberships, today).await?;
                    ended.extend(CongressusRoleProposal::record_ends(mapping, &memberships, today).await?);
                    Ok(())
                })
                .await?;
        }
        if ended.is_empty() {
            return Ok(());
        }

        let (people, mail) = vereniging
            .scope(async || {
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
                let vereniging = Vereniging::find_or_fail(vereniging).await?;
                let mail = EndedMail::new(
                    Locale::default(),
                    &vereniging.name,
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

// NOTE: Congressus API v30, "Rate limiting" and "Webhooks": calls come in bursts and retry; one
// queued watch per vereniging takes them all, and the daily run retries a failure.
#[job(name = "congressus.role_watch", unique_for = 15.minutes(), tries = 3, backoff = [1.minutes(), 5.minutes()], timeout = 10.minutes())]
impl CongressusRoleWatch {
    fn unique_id(&self) -> VerenigingId {
        self.vereniging
    }

    async fn handle(self) -> laravel::Result<()> {
        Self::run(self.vereniging).await
    }
}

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
