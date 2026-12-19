// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The retention schedule of an active vereniging: each boekjaar stays 7 years after its end and
//! one more, and is then deleted, with one notice three months before; its entries with a document
//! still current stay until their own date (docs/ARCHITECTURE.md 4.11).

mod closed_xaf;
mod kept;

pub use kept::{KeptBy, KeptMail, KeptMailing, Retention};

use laravel::db;
use laravel::mail::Mailable;
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::storage;
use laravel::time::civil::Date;
use serde_json::Value;

use crate::http::handlers::exports;
use crate::http::handlers::language::Locale;
use crate::models::{
    AuditAction, AuditRecord, Boekjaar, BoekjaarId, JournalEntryId, MailKind, Person, Role, RoleKind, User, Vereniging,
    VerenigingId, XafFile, XafFileId, today,
};

super::id! {
    /// Identifies a notice sent about a boekjaar's deletion.
    RetentionNoticeId
}

/// Returns the day the one notice about what is kept until `kept_until` is due: three months before.
// NOTE: docs/ARCHITECTURE.md 4.11 (#759 decision 6): one notice three months ahead, worded "op of na
// <datum>", so a deletion a hold postpones keeps its word.
fn notice_due_on(kept_until: Date) -> laravel::Result<Date> {
    Ok(kept_until.checked_sub(3.months())?)
}

/// Returns the first day what is kept until `kept_until` may go once its notice went on `sent_on`:
/// the day after `kept_until`, and never sooner than three months after the notice.
fn deleted_from(kept_until: Date, sent_on: Date) -> laravel::Result<Date> {
    Ok(kept_until.checked_add(1.day())?.max(sent_on.checked_add(3.months())?))
}

/// A notice sent about the deletion of a boekjaar, of an entry it kept or of the closed file read in
/// before it, so each goes once.
#[model(table = "retention_notices")]
pub struct RetentionNotice {
    pub id: RetentionNoticeId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub boekjaar_id: BoekjaarId,
    /// The kept entry the notice is about; none for the boekjaar itself.
    #[default]
    pub journal_entry_id: Option<JournalEntryId>,
    /// The closed file of the switch into the boekjaar the notice is about; none for the boekjaar.
    #[default]
    pub xaf_file_id: Option<XafFileId>,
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
/// are due, then the deletion of the oldest boekjaar whose day came.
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
            .scope(async || {
                // The kept entries go first: the boekjaar that disposed of their asset waits on them.
                kept::keep_schedule(vereniging, today).await?;
                closed_xaf::keep_schedule(vereniging, today).await?;
                keep_schedule(vereniging, today).await
            })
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
        if notice_due_on(kept_until)? > today {
            break;
        }
        let sent = RetentionNotice::query()
            .filter(RetentionNotice::vereniging_id.eq(vereniging))
            .filter(RetentionNotice::boekjaar_id.eq(boekjaar.id))
            .filter(RetentionNotice::journal_entry_id.is_null())
            .filter(RetentionNotice::xaf_file_id.is_null())
            .first()
            .await?;
        let sent_on = match sent {
            Some(sent) => sent.sent_on,
            None => {
                create!(RetentionNotice {
                    boekjaar_id: boekjaar.id,
                    sent_on: today,
                })
                .await?;
                RetentionMailing {
                    vereniging,
                    boekjaar: boekjaar.id,
                    xaf_file: None,
                    deleted_from: deleted_from(kept_until, today)?,
                }
                .dispatch()
                .await?;
                today
            }
        };
        if today < deleted_from(kept_until, sent_on)? || !erase(boekjaar, today).await? {
            break;
        }
    }

    Ok(())
}

/// Deletes `boekjaar` in the database, but for its entries whose documents outlast it, and queues
/// its files for the storage; tells whether it went.
async fn erase(boekjaar: &Boekjaar, today: Date) -> laravel::Result<bool> {
    let keep: Vec<i64> = kept::outlasting(boekjaar).await?.into_iter().map(i64::from).collect();
    let erased = db::query!(
        "SELECT outcome, coalesce(to_jsonb(document_ids), '[]') AS document_ids,
                coalesce(to_jsonb(bank_file_ids), '[]') AS bank_file_ids
           FROM erase_boekjaar({boekjaar.id}, {today}, ARRAY(SELECT jsonb_array_elements_text({keep}::jsonb)::bigint))"
    )
    .select_as::<Erased>()
    .await?
    .into_iter()
    .next()
    .or_abort(500)?;
    if erased.outcome != "erased" {
        return Ok(false);
    }
    queue_files(boekjaar.vereniging_id, erased).await?;
    AuditRecord::write(
        None,
        AuditAction::BoekjaarDeleted,
        boekjaar.id.into(),
        Some("retention"),
    )
    .await?;

    Ok(true)
}

/// Queues the files of what `erase_boekjaar` or `erase_kept_entries` deleted for the storage.
async fn queue_files(vereniging: VerenigingId, erased: Erased) -> laravel::Result<()> {
    let documents = erased.document_ids.into_iter();
    let bank_files = erased.bank_file_ids.into_iter();
    let paths = documents
        .map(|id| format!("documents/{vereniging}/{id}"))
        .chain(bank_files.map(|id| format!("bank_files/{vereniging}/{id}")));
    for path in paths {
        create!(RetentionDeletion { path }).await?;
    }

    Ok(())
}

/// Lists who hears about a deletion: the penningmeester and every bestuurslid, each in their own
/// language, and the role address of the signup.
async fn mail_recipients(vereniging: VerenigingId) -> laravel::Result<Vec<(Person, Locale)>> {
    let bestuur = Role::current()
        .filter(Role::vereniging_id.eq(vereniging))
        .filter(Role::kind.is_in([RoleKind::Penningmeester, RoleKind::Bestuur]))
        .select_column(Role::user_id);
    let users = User::query()
        .filter(User::vereniging_id.eq(vereniging))
        .filter(User::id.is_in(bestuur))
        .get()
        .await?;
    let mut recipients = Vec::with_capacity(users.len() + 1);
    for user in &users {
        recipients.push((user.person().await?, user.language().await?));
    }
    // NOTE: docs/ARCHITECTURE.md 4.3: the role address of the signup hears about retention.
    if let Some(email) = Vereniging::find_or_fail(vereniging)
        .await?
        .decrypt_role_address()
        .await?
    {
        recipients.push((
            Person {
                name: email.clone(),
                email,
            },
            Locale::default(),
        ));
    }

    Ok(recipients)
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
    /// The entries with a document on a debiteuren or crediteuren account not at zero, each its
    /// number and docRefs, for the penningmeester to mark one still open as current.
    open: Vec<String>,
    /// Whether the notice is about the closed file read in from the package before.
    xaf: bool,
    link: String,
}

/// The year a [`RetentionMail`] is about: a boekjaar, or the closed file read in before the first.
#[derive(Debug)]
pub struct Year {
    pub starts_on: Date,
    pub ends_on: Date,
    /// The first day it may be deleted.
    pub deleted_from: Date,
    /// The entries that may belong to a claim still open, as [`RetentionMail`] lists them.
    pub open: Vec<String>,
    /// Whether the year is the closed file of a switch.
    pub xaf: bool,
}

impl RetentionMail {
    /// Writes the notice to the bestuur of `vereniging` that `year` is deleted on or after its day,
    /// in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, vereniging: &str, year: &Year) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "boekjaar_retention")?;
        let why = crate::mail::why(&t, "boekjaar_retention")?.replace(":vereniging", vereniging);
        let deleted_on = year.deleted_from.to_string();
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging).replace(":date", &deleted_on),
            t,
            why,
            locale,
            starts_on: year.starts_on.to_string(),
            ends_on: year.ends_on.to_string(),
            deleted_on,
            vereniging: vereniging.to_owned(),
            open: year.open.clone(),
            xaf: year.xaf,
            link: route!(exports::index)?,
        })
    }
}

#[derive(db::FromRow)]
struct OpenEntry {
    number: i64,
    #[db(json)]
    documents: Vec<i64>,
}

/// Lists the entries of `boekjaar` with a document not marked current that post to a debiteuren or
/// crediteuren account whose saldo is not zero: one of them may belong to a claim still open.
// NOTE: RGS 3.9: BVorDeb holds the handelsdebiteuren, BSchCre the crediteuren; docs/ARCHITECTURE.md
// 4.11 (owner, 2026-12-18): OpenCash matches no open items and asks the penningmeester instead.
async fn possibly_open(boekjaar: &Boekjaar) -> laravel::Result<Vec<String>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    let rows = db::query!(
        "SELECT e.number, to_jsonb(array_agg(d.id ORDER BY d.id)) AS documents
           FROM journal_entries e
           JOIN documents d ON d.vereniging_id = e.vereniging_id AND d.journal_entry_id = e.id
          WHERE e.vereniging_id = {vereniging} AND e.boekjaar_id = {id}
            AND NOT d.current_open AND d.current_until IS NULL
            AND EXISTS (
                SELECT FROM journal_lines l
                  JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
                 WHERE l.vereniging_id = e.vereniging_id AND l.journal_entry_id = e.id
                   AND (a.rgs_code LIKE 'BVorDeb%' OR a.rgs_code LIKE 'BSchCre%')
                   AND (SELECT coalesce(sum(x.amount), 0) FROM ledger_lines x
                         WHERE x.vereniging_id = a.vereniging_id AND x.account_id = a.id) <> 0)
          GROUP BY e.id, e.number
          ORDER BY e.number"
    )
    .select_as::<OpenEntry>()
    .await?;

    Ok(rows
        .into_iter()
        .map(|row| {
            let refs: Vec<String> = row.documents.iter().map(|id| format!("D{id}")).collect();
            format!("{} ({})", boekjaar.entry_number(row.number), refs.join(", "))
        })
        .collect())
}

/// The job that sends [`RetentionMail`] to the penningmeester, the bestuur and the vereniging's
/// role address, each person in their own language. It waits on the queue with ids only.
#[derive(Debug, Queueable)]
pub struct RetentionMailing {
    pub vereniging: VerenigingId,
    pub boekjaar: BoekjaarId,
    /// The closed file read in before `boekjaar` when the notice is about that file.
    pub xaf_file: Option<XafFileId>,
    /// The first day it may be deleted.
    pub deleted_from: Date,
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
                let year = if let Some(file) = self.xaf_file {
                    let Some(file) = XafFile::query()
                        .filter(XafFile::vereniging_id.eq(vereniging) & XafFile::id.eq(file))
                        .first()
                        .await?
                    else {
                        return Ok(Vec::new());
                    };
                    Year {
                        starts_on: file.starts_on,
                        ends_on: file.ends_on,
                        deleted_from: self.deleted_from,
                        open: Vec::new(),
                        xaf: true,
                    }
                } else {
                    Year {
                        starts_on: boekjaar.starts_on,
                        ends_on: boekjaar.ends_on,
                        deleted_from: self.deleted_from,
                        open: possibly_open(&boekjaar).await?,
                        xaf: false,
                    }
                };
                let name = Vereniging::find_or_fail(vereniging).await?.name;
                let mut mails = Vec::new();
                for (person, locale) in mail_recipients(vereniging).await? {
                    let mail = RetentionMail::new(locale, &name, &year)?;
                    mails.push((person, mail));
                }

                Ok(mails)
            })
            .await?;
        for (person, mail) in mails {
            if let Some(pending) = MailKind::RetentionNotice.to(&person).await? {
                pending.send(mail).await?;
            }
        }

        Ok(())
    }
}
