// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The member sync of a vereniging with a Congressus key (#995): the members of the chosen statuses
//! become relaties and, while the vereniging lets them sign in through its Congressus issuer, users
//! without a role. It runs daily and whenever a signed webhook call says something changed.

use std::collections::HashSet;

use laravel::db;
use laravel::queue::{IntoMiddleware, Queueable, job};

use crate::congressus::members::Member;
use crate::congressus::{self, Congressus, CongressusError};
use crate::models::{
    CongressusKey, CongressusWebhook, Issuer, IssuerKind, Relatie, SyncOutcome, User, Vereniging, VerenigingId, today,
};

/// The job that syncs one vereniging's members. It waits on the queue with the vereniging's id only.
#[derive(Debug, Queueable)]
pub struct CongressusMemberSync {
    pub vereniging: VerenigingId,
}

/// What the run read from the key before it calls Congressus.
struct Settings {
    congressus: Congressus,
    statuses: Option<Vec<i64>>,
    /// The members get a user: the switch is on and the vereniging signs in through Congressus.
    admit: bool,
}

impl CongressusMemberSync {
    /// Queues the sync of every approved vereniging with a Congressus key that has not reached its
    /// read-only days.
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

    /// Reads the members of the chosen statuses, keeps each one's relatie and user, marks those no
    /// longer read as left, and records how the run ended. A list Congressus cut short marks nobody
    /// as left.
    ///
    /// # Errors
    ///
    /// Returns [`CongressusError::RateLimited`], and `Unreachable`, `Failed`, `Unreadable` or
    /// `Gate` after recording the outage, so the job waits and retries; a
    /// [`crate::encryption::KeyError`], and the database's error.
    pub async fn run(vereniging: VerenigingId) -> laravel::Result<()> {
        let Some(settings) = vereniging.scope(async || settings(vereniging).await).await? else {
            return Ok(());
        };
        // NOTE: docs/ARCHITECTURE.md 4.4: the daily sync reads Congressus itself, so a webhook
        // Congressus refuses only delays the news; the next run registers it again.
        if let Err(error) = CongressusWebhook::register(vereniging, &settings.congressus).await {
            tracing::warn!(vereniging = %vereniging, error = %error, "a Congressus webhook registration failed");
        }
        let outcome = match read(&settings).await {
            Ok((members, complete)) => {
                vereniging
                    .scope(async || keep(vereniging, &members, complete, settings.admit).await)
                    .await?;
                SyncOutcome::Synced
            }
            Err(error @ CongressusError::RateLimited(_)) => return Err(error.into()),
            Err(CongressusError::Expired) => SyncOutcome::Expired,
            Err(CongressusError::Refused(_)) => SyncOutcome::Refused,
            Err(
                error @ (CongressusError::Unreachable(_)
                | CongressusError::Failed(_)
                | CongressusError::Unreadable
                | CongressusError::Gate(_)),
            ) => {
                vereniging
                    .scope(async || CongressusKey::record_member_sync(vereniging, SyncOutcome::Unreachable).await)
                    .await?;
                return Err(error.into());
            }
        };
        vereniging
            .scope(async || CongressusKey::record_member_sync(vereniging, outcome).await)
            .await
    }
}

async fn settings(vereniging: VerenigingId) -> laravel::Result<Option<Settings>> {
    let Some(key) = CongressusKey::of(vereniging).await? else {
        return Ok(None);
    };
    // NOTE: docs/ARCHITECTURE.md 4.11 ("Inactief"): a dormant vereniging has its koppelingen off.
    if Vereniging::find_or_fail(vereniging).await?.is_dormant()? {
        return Ok(None);
    }
    let congressus = Issuer::of(vereniging)
        .await?
        .is_some_and(|issuer| issuer.kind == IssuerKind::Congressus);

    Ok(Some(Settings {
        admit: key.members_sign_in && congressus,
        statuses: key.member_statuses.as_ref().map(|statuses| statuses.0.clone()),
        congressus: key.api().await?,
    }))
}

/// Reads the members of the chosen statuses, and whether Congressus gave the whole list.
async fn read(settings: &Settings) -> Result<(Vec<Member>, bool), CongressusError> {
    let statuses = match &settings.statuses {
        Some(statuses) => statuses.clone(),
        // NOTE: Congressus API v30 OpenAPI, schema `MemberStatus`: an archived status cannot sign in
        // on the website, and a deceased one marks members who passed away.
        None => default_statuses(&settings.congressus).await?,
    };
    if statuses.is_empty() {
        return Ok((Vec::new(), true));
    }
    let listed = settings.congressus.members(&statuses).await?;

    Ok((listed.items, !listed.more))
}

/// Returns every status in use that is neither archived nor deceased.
///
/// # Errors
///
/// Returns a [`CongressusError`] when Congressus gives no list.
pub async fn default_statuses(congressus: &Congressus) -> Result<Vec<i64>, CongressusError> {
    Ok(congressus
        .member_statuses()
        .await?
        .items
        .into_iter()
        .filter(|status| !status.archived && !status.deceased)
        .map(|status| status.id)
        .collect())
}

async fn keep(vereniging: VerenigingId, members: &[Member], complete: bool, admit: bool) -> laravel::Result<()> {
    let mut kept = HashSet::with_capacity(members.len());
    for member in members {
        let user = User::keep_member(vereniging, member, admit).await?;
        let relatie = Relatie::keep_member(vereniging, member, user.map(|user| user.id)).await?;
        kept.extend(relatie.congressus_member_index);
    }
    if !complete {
        tracing::warn!(vereniging = %vereniging, "Congressus listed more members than the sync reads");
        return Ok(());
    }
    User::leave_members(vereniging, &kept).await?;

    Relatie::leave_members(vereniging, &kept).await
}

// NOTE: Congressus API v30, "Rate limiting" and "Webhooks": one queued sync per vereniging takes a
// burst of calls, the debounce keeping the latest dispatch; the `polite` middleware waits out a 429
// or an outage, and the daily run retries a failure.
#[job(
    name = "congressus.member_sync",
    queue = "congressus",
    debounce_for = 2.minutes(),
    max_wait = 15.minutes(),
    retry_for = 2.hours(),
    timeout = 30.minutes(),
)]
impl CongressusMemberSync {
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
