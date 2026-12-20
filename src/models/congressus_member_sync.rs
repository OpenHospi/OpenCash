// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The member sync of a vereniging with a Congressus key (#995): the members of the chosen statuses
//! become relaties and, while the vereniging lets them sign in through its Congressus issuer, users
//! without a role. It runs each night in the vereniging's slot; a signed member webhook call reads
//! only the members it names.

use std::collections::HashSet;

use laravel::db;
use laravel::prelude::*;
use laravel::queue::{IntoMiddleware, Queueable, job};

use crate::congressus::members::{Member, MemberStatus, Status};
use crate::congressus::{self, Congressus, CongressusError};
use crate::models::{
    CongressusKey, CongressusWebhook, Issuer, IssuerKind, Leaving, Relatie, SyncOutcome, User, Vereniging,
    VerenigingId, today,
};

/// The job that syncs one vereniging's members. It waits on the queue with the vereniging's id only.
#[derive(Debug, Queueable)]
pub struct CongressusMemberSync {
    pub vereniging: VerenigingId,
}

/// The job that reads one member a member webhook call named. It waits on the queue with the ids
/// only.
#[derive(Debug, Queueable)]
pub struct CongressusMemberChange {
    pub vereniging: VerenigingId,
    /// The member's id in Congressus.
    pub member: i64,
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
    /// read-only days and whose night slot falls in the coming hour, delayed to that minute.
    ///
    /// # Errors
    ///
    /// Returns the database's or the queue's error.
    pub async fn dispatch_due() -> laravel::Result<()> {
        let today = today()?;
        let due = db::query!("SELECT verenigingen_with_congressus_key({today})")
            .select_as::<VerenigingId>()
            .await?;
        for vereniging in due {
            if let Some(wait) = congressus::due_within_the_hour(vereniging)? {
                Self { vereniging }.dispatch().delay(wait.minutes()).await?;
            }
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
        // Congressus refuses only delays the news; a missing right shows on the Congressus page.
        let registered = CongressusWebhook::register(vereniging, &settings.congressus).await;
        let refused = registered.as_ref().is_err_and(|error| {
            matches!(
                error.downcast_ref::<CongressusError>(),
                Some(CongressusError::Refused(403))
            )
        });
        if let Err(error) = &registered {
            tracing::warn!(vereniging = %vereniging, error = %error, "a Congressus webhook registration failed");
        }
        if registered.is_ok() || refused {
            vereniging
                .scope(async || CongressusKey::record_webhook(vereniging, refused).await)
                .await?;
        }
        let outcome = match read(&settings).await {
            Ok((statuses, members, complete)) => {
                vereniging
                    .scope(async || {
                        CongressusKey::keep_statuses(vereniging, &statuses).await?;
                        keep(vereniging, &members, complete, settings.admit).await
                    })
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

impl CongressusMemberChange {
    /// Reads the member and keeps its relatie and user while its status counts; a member Congressus
    /// removed or whose status no longer counts is marked as left.
    ///
    /// # Errors
    ///
    /// Returns [`CongressusError::RateLimited`], `Unreachable`, `Failed`, `Unreadable` or `Gate`, so
    /// the job waits and retries; a [`crate::encryption::KeyError`], and the database's error.
    pub async fn run(vereniging: VerenigingId, member: i64) -> laravel::Result<()> {
        let Some(settings) = vereniging.scope(async || settings(vereniging).await).await? else {
            return Ok(());
        };
        let read = match settings.congressus.member(member).await {
            Ok(read) => Some(read),
            // NOTE: Congressus API v30 OpenAPI, `GET /v30/members/{obj_id}`: `404` for a member the
            // administration no longer holds.
            Err(CongressusError::Failed(404)) => None,
            // NOTE: the night's member sync records an expired or refused key on Koppelingen.
            Err(CongressusError::Expired | CongressusError::Refused(_)) => return Ok(()),
            Err(error) => return Err(error.into()),
        };
        vereniging
            .scope(
                async || match read.filter(|read| counts(read, settings.statuses.as_deref())) {
                    Some(read) => {
                        let user = User::keep_member(vereniging, &read, settings.admit).await?;
                        Relatie::keep_member(vereniging, &read, user.map(|user| user.id))
                            .await
                            .map(drop)
                    }
                    None => {
                        let index = User::index_of_congressus_member(vereniging, member).await?;
                        User::leave_members(vereniging, Leaving::Only(&index)).await?;
                        Relatie::leave_members(vereniging, Leaving::Only(&index)).await
                    }
                },
            )
            .await
    }
}

/// Whether the member counts for the sync: not removed, and in a chosen status or, without a choice,
/// in a status that is neither archived nor deceased.
// NOTE: Congressus API v30 OpenAPI, schemas `Member` (`deleted`, `status`) and `MembershipStatus`
// (`status_id`, `archived`, `deceased`): the default the full sync reads by `default_statuses`.
fn counts(member: &Member, statuses: Option<&[i64]>) -> bool {
    !member.deleted
        && member.status.is_some_and(|status: MemberStatus| match statuses {
            Some(statuses) => statuses.contains(&status.status_id),
            None => !status.archived && !status.deceased,
        })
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

/// Reads the statuses in use and the members of the chosen ones, and whether Congressus gave the
/// whole list.
async fn read(settings: &Settings) -> Result<(Vec<Status>, Vec<Member>, bool), CongressusError> {
    // NOTE: the Congressus page shows the statuses the sync read, so a page view never calls
    // Congressus (#1054).
    let listed = settings.congressus.member_statuses().await?.items;
    let statuses = match &settings.statuses {
        Some(statuses) => statuses.clone(),
        None => default_statuses(&listed),
    };
    if statuses.is_empty() {
        return Ok((listed, Vec::new(), true));
    }
    let members = settings.congressus.members(&statuses).await?;

    Ok((listed, members.items, !members.more))
}

/// Returns every status of `listed` that is neither archived nor deceased.
// NOTE: Congressus API v30 OpenAPI, schema `MemberStatus`: an archived status cannot sign in on the
// website, and a deceased one marks members who passed away.
#[must_use]
pub fn default_statuses(listed: &[Status]) -> Vec<i64> {
    listed
        .iter()
        .filter(|status| !status.archived && !status.deceased)
        .map(|status| status.id)
        .collect()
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
    User::leave_members(vereniging, Leaving::AllBut(&kept)).await?;

    Relatie::leave_members(vereniging, Leaving::AllBut(&kept)).await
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

// NOTE: Congressus API v30, "Webhooks": Congressus may call more than once for one change; one queued
// read per member takes them all, the debounce keeping the latest dispatch, so a call during a run
// is read again afterwards.
#[job(
    name = "congressus.member_change",
    queue = "congressus",
    debounce_for = 1.minutes(),
    max_wait = 10.minutes(),
    retry_for = 2.hours(),
    timeout = 5.minutes(),
)]
impl CongressusMemberChange {
    fn debounce_id(&self) -> String {
        format!("{}:{}", self.vereniging, self.member)
    }

    fn middleware(&self) -> impl IntoMiddleware {
        congressus::polite
    }

    async fn handle(self) -> laravel::Result<()> {
        Self::run(self.vereniging, self.member).await
    }
}
