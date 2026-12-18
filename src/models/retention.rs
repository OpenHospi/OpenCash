// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The retention schedule of an active vereniging: each boekjaar stays 7 years after its end, then
//! 1 year for the export only, and is then deleted, with three notices before
//! (docs/ARCHITECTURE.md 4.11).

use laravel::db;
use laravel::mail::{self, Mailable};
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::storage;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::http::handlers::exports;
use crate::http::handlers::language::Locale;
use crate::models::{
    AuditAction, AuditRecord, Boekjaar, BoekjaarId, Person, Role, RoleKind, User, Vereniging, VerenigingId, today,
};

super::id! {
    /// Identifies a notice sent about a boekjaar's deletion.
    RetentionNoticeId
}

/// A notice before a boekjaar is deleted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Notice {
    ThreeMonths,
    OneMonth,
    OneWeek,
}

impl Notice {
    /// The notices, the earliest first.
    const ALL: [Self; 3] = [Self::ThreeMonths, Self::OneMonth, Self::OneWeek];

    /// Returns the day this notice is due for a boekjaar kept until `kept_until`.
    // NOTE: docs/ARCHITECTURE.md 4.11 (owner, 2026-12-15): the whole bestuur hears 3 months, 1 month
    // and 1 week before.
    fn due_on(self, kept_until: Date) -> laravel::Result<Date> {
        Ok(match self {
            Self::ThreeMonths => kept_until.checked_sub(3.months())?,
            Self::OneMonth => kept_until.checked_sub(1.month())?,
            Self::OneWeek => kept_until.checked_sub(7.days())?,
        })
    }
}

/// A notice sent about the deletion of a boekjaar, so each goes once.
#[model(table = "retention_notices")]
pub struct RetentionNotice {
    pub id: RetentionNoticeId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub boekjaar_id: BoekjaarId,
    pub notice: Notice,
    pub sent_on: Date,
}

/// What `erase_boekjaar` in the database did with a boekjaar.
#[derive(Debug, db::FromRow)]
struct Erased {
    outcome: String,
    #[db(json)]
    document_ids: Vec<i64>,
    #[db(json)]
    bank_file_ids: Vec<i64>,
}

/// A file of a deleted boekjaar that waits to leave the storage.
#[model(table = "retention_deletions")]
struct RetentionDeletion {
    id: i64,
    #[default]
    vereniging_id: VerenigingId,
    path: String,
}

/// Runs the schedule for every vereniging with a boekjaar near or past its end: the notices that
/// are due, then the deletion of the oldest boekjaar whose last notice went a week before.
///
/// # Errors
///
/// Returns the database's error and the storage's error; a later run finishes what failed.
pub async fn run() -> laravel::Result<()> {
    let today = today()?;
    let due = db::query!("SELECT verenigingen_with_retention_due({today})")
        .select_as::<VerenigingId>()
        .await?;
    for vereniging in due {
        vereniging
            .scope(async || keep_schedule(vereniging, today).await)
            .await?;
        delete_files(vereniging).await?;
    }

    Ok(())
}

async fn keep_schedule(vereniging: VerenigingId, today: Date) -> laravel::Result<()> {
    let boekjaren = Boekjaar::query()
        .filter(Boekjaar::vereniging_id.eq(vereniging))
        .filter(Boekjaar::erased_on.is_null())
        .order_by(Boekjaar::starts_on)
        .get()
        .await?;
    for boekjaar in &boekjaren {
        let kept_until = boekjaar.kept_until()?;
        if Notice::ThreeMonths.due_on(kept_until)? > today {
            break;
        }
        send_due_notice(boekjaar, kept_until, today).await?;
        let last_notice = RetentionNotice::query()
            .filter(RetentionNotice::vereniging_id.eq(vereniging))
            .filter(RetentionNotice::boekjaar_id.eq(boekjaar.id))
            .filter(RetentionNotice::notice.eq(Notice::OneWeek))
            .first()
            .await?;
        // NOTE: docs/ARCHITECTURE.md 4.11: the bestuur always has a week after the last notice.
        let warned = last_notice.is_some_and(|notice| notice.sent_on.checked_add(7.days()).is_ok_and(|on| on <= today));
        if today <= kept_until || !warned || !erase(boekjaar, today).await? {
            break;
        }
    }

    Ok(())
}

/// Sends the latest notice that is due and not sent yet; an earlier one a late run skipped counts
/// as sent with it.
async fn send_due_notice(boekjaar: &Boekjaar, kept_until: Date, today: Date) -> laravel::Result<()> {
    let sent = RetentionNotice::query()
        .filter(RetentionNotice::vereniging_id.eq(boekjaar.vereniging_id))
        .filter(RetentionNotice::boekjaar_id.eq(boekjaar.id))
        .get()
        .await?;
    let mut due = Vec::new();
    for notice in Notice::ALL {
        if notice.due_on(kept_until)? <= today && !sent.iter().any(|sent| sent.notice == notice) {
            due.push(notice);
        }
    }
    if due.is_empty() {
        return Ok(());
    }
    for notice in due {
        create!(RetentionNotice {
            boekjaar_id: boekjaar.id,
            notice,
            sent_on: today,
        })
        .await?;
    }
    RetentionMailing {
        vereniging: boekjaar.vereniging_id,
        boekjaar: boekjaar.id,
    }
    .dispatch()
    .await
    .map(drop)
}

/// Deletes `boekjaar` in the database and queues its files for the storage; tells whether it went.
async fn erase(boekjaar: &Boekjaar, today: Date) -> laravel::Result<bool> {
    let erased = db::query!(
        "SELECT outcome, coalesce(to_jsonb(document_ids), '[]') AS document_ids,
                coalesce(to_jsonb(bank_file_ids), '[]') AS bank_file_ids
           FROM erase_boekjaar({boekjaar.id}, {today})"
    )
    .select_as::<Erased>()
    .await?
    .into_iter()
    .next()
    .or_abort(500)?;
    if erased.outcome != "erased" {
        return Ok(false);
    }
    let vereniging = boekjaar.vereniging_id;
    let documents = erased.document_ids.into_iter();
    let bank_files = erased.bank_file_ids.into_iter();
    let paths = documents
        .map(|id| format!("documents/{vereniging}/{id}"))
        .chain(bank_files.map(|id| format!("bank_files/{vereniging}/{id}")));
    for path in paths {
        create!(RetentionDeletion { path }).await?;
    }
    AuditRecord::write(
        None,
        AuditAction::BoekjaarDeleted,
        boekjaar.id.into(),
        Some("retention"),
    )
    .await?;

    Ok(true)
}

/// Deletes the files of deleted boekjaren from the storage, each row after its file is gone.
async fn delete_files(vereniging: VerenigingId) -> laravel::Result<()> {
    let waiting = vereniging
        .scope(async || {
            RetentionDeletion::query()
                .filter(RetentionDeletion::vereniging_id.eq(vereniging))
                .get()
                .await
        })
        .await?;
    for deletion in waiting {
        storage::delete_directory(&deletion.path).await?;
        vereniging
            .scope(async || {
                RetentionDeletion::query()
                    .filter(RetentionDeletion::vereniging_id.eq(vereniging))
                    .filter(RetentionDeletion::id.eq(deletion.id))
                    .delete()
                    .await
            })
            .await?;
    }

    Ok(())
}

/// The e-mail that tells the bestuur a boekjaar of their vereniging is about to be deleted.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.boekjaar-retention")]
pub struct RetentionMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    starts_on: String,
    ends_on: String,
    deleted_on: String,
    vereniging: String,
    link: String,
}

impl RetentionMail {
    /// Writes the notice to the bestuur of `vereniging` that the boekjaar from `starts_on` to
    /// `ends_on` is deleted after `kept_until`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read or the date leaves the calendar.
    pub fn new(
        locale: Locale,
        vereniging: &str,
        starts_on: Date,
        ends_on: Date,
        kept_until: Date,
    ) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "boekjaar_retention")?;
        let why = crate::mail::why(&t, "boekjaar_retention")?.replace(":vereniging", vereniging);
        let deleted_on = kept_until.checked_add(1.day())?.to_string();
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging).replace(":date", &deleted_on),
            t,
            why,
            locale,
            starts_on: starts_on.to_string(),
            ends_on: ends_on.to_string(),
            deleted_on,
            vereniging: vereniging.to_owned(),
            link: route!(exports::index)?,
        })
    }
}

/// The job that sends [`RetentionMail`] to the penningmeester, the bestuur and the vereniging's
/// role address, each person in their own language. It waits on the queue with ids only.
#[derive(Debug, Queueable)]
pub struct RetentionMailing {
    pub vereniging: VerenigingId,
    pub boekjaar: BoekjaarId,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "boekjaar.retention_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl RetentionMailing {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let mails = vereniging
            .scope(async || {
                let Some(boekjaar) = Boekjaar::query()
                    .filter(Boekjaar::vereniging_id.eq(vereniging))
                    .filter(Boekjaar::id.eq(self.boekjaar))
                    .first()
                    .await?
                else {
                    return Ok(Vec::new());
                };
                let kept_until = boekjaar.kept_until()?;
                let found = Vereniging::find_or_fail(vereniging).await?;
                let bestuur = Role::current()
                    .filter(Role::vereniging_id.eq(vereniging))
                    .filter(Role::kind.is_in([RoleKind::Penningmeester, RoleKind::Bestuur]))
                    .select_column(Role::user_id);
                let users = User::query()
                    .filter(User::vereniging_id.eq(vereniging))
                    .filter(User::id.is_in(bestuur))
                    .get()
                    .await?;
                let mut mails = Vec::with_capacity(users.len() + 1);
                for user in &users {
                    let mail = RetentionMail::new(
                        user.language().await?,
                        &found.name,
                        boekjaar.starts_on,
                        boekjaar.ends_on,
                        kept_until,
                    )?;
                    mails.push((user.person().await?, mail));
                }
                // NOTE: docs/ARCHITECTURE.md 4.3: the role address of the signup hears about retention.
                if let Some(email) = found.decrypt_role_address().await? {
                    let mail = RetentionMail::new(
                        Locale::default(),
                        &found.name,
                        boekjaar.starts_on,
                        boekjaar.ends_on,
                        kept_until,
                    )?;
                    mails.push((
                        Person {
                            name: email.clone(),
                            email,
                        },
                        mail,
                    ));
                }

                Ok(mails)
            })
            .await?;
        for (person, mail) in mails {
            mail::to(&person).send(mail).await?;
        }

        Ok(())
    }
}
