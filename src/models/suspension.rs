// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A vereniging the stichting's bestuur suspended: it reads and exports, changes nothing, and its
//! bestuur hears the reason at once, and again when the suspension ends (verwerkersovereenkomst
//! artikel 15 lid 8; docs/ARCHITECTURE.md 4.1).

use laravel::db;
use laravel::errors::Status;
use laravel::mail::Mailable;
use laravel::model::model;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use serde_json::Value;

use crate::http::handlers::language::Locale;
use crate::http::handlers::sign_in;
use crate::models::{MailKind, Role, RoleKind, User, Vereniging, VerenigingId};

/// Why a suspended vereniging refuses a change.
#[derive(Debug, thiserror::Error, Status)]
pub enum SuspensionError {
    #[error("the stichting suspended the vereniging, so it reads only")]
    #[status(403)]
    Suspended,
}

/// A suspension or its lift, with the reason the stichting's bestuur gave. The database writes it
/// beside the admin's decision.
#[model(table = "suspension_notices")]
pub struct SuspensionNotice {
    pub id: i64,
    pub vereniging_id: VerenigingId,
    pub lifted: bool,
    pub reason: String,
    pub dispatched: bool,
}

impl SuspensionNotice {
    /// Returns the reason of the vereniging's current suspension, read in its scope.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn current_reason(vereniging: VerenigingId) -> laravel::Result<Option<String>> {
        Ok(Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .filter(Self::lifted.eq(false))
            .order_by(Self::id.desc())
            .first()
            .await?
            .map(|notice| notice.reason))
    }
}

/// Queues the mail of every suspension and lift not yet handed on, each once.
///
/// # Errors
///
/// Returns the database's or the queue's error; a later run hands on what failed.
pub async fn send_due() -> laravel::Result<()> {
    let due = db::query!("SELECT notice_id, vereniging_id FROM suspension_notices_due()")
        .select_as::<(i64, VerenigingId)>()
        .await?;
    for (notice, vereniging) in due {
        SuspensionMailing { notice, vereniging }.dispatch().await?;
        vereniging
            .scope(async || {
                db::query!("UPDATE suspension_notices SET dispatched = true WHERE id = {notice}")
                    .statement()
                    .await
                    .map(drop)
            })
            .await?;
    }

    Ok(())
}

/// The e-mail that tells the bestuur the stichting suspended the vereniging, or lifted the
/// suspension, and why.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.suspension")]
pub struct SuspensionMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    kind: &'static str,
    vereniging: String,
    reason: String,
    link: String,
}

impl SuspensionMail {
    /// Writes the notice of a suspension, or of its lift, of `vereniging` in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, vereniging: &str, notice: &SuspensionNotice) -> laravel::Result<Self> {
        let kind = if notice.lifted {
            "suspension_lifted"
        } else {
            "suspended"
        };
        let (t, subject) = crate::mail::strings(locale, kind)?;
        let why = crate::mail::why(&t, kind)?.replace(":vereniging", vereniging);
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            kind,
            vereniging: vereniging.to_owned(),
            reason: notice.reason.clone(),
            link: route!(sign_in::show)?,
        })
    }
}

/// The job that sends [`SuspensionMail`] to every holder of the penningmeester and bestuur roles
/// and to the vereniging's role address, each person in their own language. It waits on the queue
/// with the notice's id and the vereniging's id only.
#[derive(Debug, Queueable)]
pub struct SuspensionMailing {
    pub notice: i64,
    pub vereniging: VerenigingId,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "vereniging.suspension_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl SuspensionMailing {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let found = vereniging
            .scope(async || {
                let Some(notice) = SuspensionNotice::find(self.notice).await? else {
                    return Ok(None);
                };
                let holders = Role::current()
                    .filter(Role::vereniging_id.eq(vereniging))
                    .filter(Role::kind.is_in([RoleKind::Penningmeester, RoleKind::Bestuur]))
                    .select_column(Role::user_id);
                let users = User::query()
                    .filter(User::vereniging_id.eq(vereniging))
                    .filter(User::id.is_in(holders))
                    .get()
                    .await?;
                let mut people = Vec::with_capacity(users.len());
                for user in &users {
                    people.push((user.person().await?, user.language().await?));
                }
                let found = Vereniging::find_or_fail(vereniging).await?;
                let role_address = found.decrypt_role_address().await?;

                Ok(Some((notice, people, found.name, role_address)))
            })
            .await?;
        // A vereniging deleted since gets nothing.
        let Some((notice, people, named, role_address)) = found else {
            return Ok(());
        };
        for (person, locale) in &people {
            if let Some(pending) = MailKind::SuspensionNotice.to(person).await? {
                pending.send(SuspensionMail::new(*locale, &named, &notice)?).await?;
            }
        }
        if let Some(email) = role_address
            && let Some(pending) = MailKind::SuspensionNotice.to(email.as_str()).await?
        {
            pending
                .send(SuspensionMail::new(Locale::default(), &named, &notice)?)
                .await?;
        }

        Ok(())
    }
}
