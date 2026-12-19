// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The watch over the mapped Congressus groups of a vereniging (#56): it proposes the roles of new
//! memberships and tells the penningmeester when a membership behind a confirmed role ended. It
//! runs daily and whenever a signed webhook call says something changed.

use laravel::db;
use laravel::queue::{IntoMiddleware, Queueable, job};

use crate::congressus;

use crate::mail::RoleEndedNotice;
use crate::models::{
    CongressusKey, CongressusRoleMapping, CongressusRoleProposal, CongressusWebhook, Vereniging, VerenigingId, today,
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
    /// membership behind a confirmed role that ended, and queues one mail to the penningmeester.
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
            let memberships = mapping.memberships(&congressus, today).await?;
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

        RoleEndedNotice {
            vereniging,
            proposals: ended.iter().map(|proposal| proposal.id).collect(),
        }
        .dispatch()
        .await
        .map(drop)
    }
}

// NOTE: Congressus API v30, "Rate limiting" and "Webhooks": calls come in bursts and retry; one
// queued watch per vereniging takes them all; the debounce keeps the latest dispatch, so a call
// during a run is never lost; the `polite` middleware waits out a 429 or an outage, and the daily
// run retries a failure.
#[job(name = "congressus.role_watch", queue = "congressus", debounce_for = 2.minutes(), max_wait = 15.minutes(), retry_for = 2.hours(), timeout = 30.minutes())]
impl CongressusRoleWatch {
    fn debounce_id(&self) -> VerenigingId {
        self.vereniging
    }

    fn middleware(&self) -> impl IntoMiddleware {
        congressus::polite
    }

    async fn handle(self) -> laravel::Result<()> {
        Self::run(self.vereniging).await
    }
}
