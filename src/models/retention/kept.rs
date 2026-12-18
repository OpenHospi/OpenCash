// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The entries a deleted boekjaar keeps because a document of them is still current: an asset on
//! the balance sheet, or a contract or claim the penningmeester marked "Actueel tot". Each goes on
//! its own date, after the same three notices (docs/ARCHITECTURE.md 4.11).

use std::collections::BTreeMap;

use laravel::db;
use laravel::mail::{self, Mailable};
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::time::civil::Date;
use serde::Serialize;
use serde_json::Value;

use super::{Erased, Notice, RetentionNotice, mail_recipients, queue_files};
use crate::http::handlers::exports;
use crate::http::handlers::language::Locale;
use crate::models::{
    Asset, AuditAction, AuditRecord, Boekjaar, BoekjaarId, Document, JournalEntry, JournalEntryId, Vereniging,
    VerenigingId,
};

/// What sets how long the documents of an entry are kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KeptBy {
    /// Seven years after the end of its boekjaar.
    Boekjaar,
    /// An asset the entry bought, wrote off or disposed of.
    Activum,
    /// A document the penningmeester marked as current.
    Actueel,
}

/// Until when the documents of an entry are kept, and what sets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Retention {
    /// The last day of the retention; `None` while an asset is on the balance sheet or a document
    /// still runs.
    pub until: Option<Date>,
    pub by: KeptBy,
}

impl Retention {
    /// Returns the retention of the documents of `entry`, in a boekjaar that ends on
    /// `boekjaar_ends_on`: the latest of seven years after that end, the terms of its assets, and
    /// seven years after the end of the boekjaar that holds each document's "Actueel tot".
    ///
    /// # Errors
    ///
    /// Returns the database's error, and an overflow past the calendar's end.
    // NOTE: BW 2:10 lid 3 and AWR art. 52 lid 4; Belastingdienst, "Hoelang moet u gegevens
    // bewaren?": the term starts once a document is no longer current.
    pub async fn of(entry: &JournalEntry, boekjaar_ends_on: Date) -> laravel::Result<Self> {
        let base = boekjaar_ends_on.checked_add(7.years())?;
        let until = Asset::retention(entry, boekjaar_ends_on).await?;
        let mut retention = Self {
            until,
            by: if until == Some(base) {
                KeptBy::Boekjaar
            } else {
                KeptBy::Activum
            },
        };
        let vereniging = entry.vereniging_id;
        for document in Document::of_entry(entry).await? {
            let current = match (document.current_open, document.current_until) {
                (true, _) => None,
                (false, Some(day)) => db::query!(
                    "SELECT ends_on FROM boekjaren
                      WHERE vereniging_id = {vereniging} AND {day} BETWEEN starts_on AND ends_on"
                )
                .scalar::<Date>()
                .await?
                .map(|end| end.checked_add(7.years()))
                .transpose()?,
                (false, None) => continue,
            };
            retention.extend(current);
        }

        Ok(retention)
    }

    /// Takes a document's term when it runs later, or without end.
    fn extend(&mut self, until: Option<Date>) {
        if let Some(now) = self.until
            && until.is_none_or(|until| until > now)
        {
            self.until = until;
            self.by = KeptBy::Actueel;
        }
    }

    /// Returns the last day the entry stays in OpenCash: one year after its retention, for the
    /// export only.
    ///
    /// # Errors
    ///
    /// Returns an overflow past the calendar's end.
    pub fn kept_until(&self) -> laravel::Result<Option<Date>> {
        Ok(self.until.map(|until| until.checked_add(1.year())).transpose()?)
    }
}

/// An entry a deleted boekjaar kept.
#[model(table = "kept_entries")]
struct KeptEntry {
    id: i64,
    #[default]
    vereniging_id: VerenigingId,
    journal_entry_id: JournalEntryId,
    boekjaar_id: BoekjaarId,
    kept_on: Date,
}

/// Lists the entries of `boekjaar` whose documents outlast it: an asset or a current document
/// keeps them past seven years after its end.
///
/// # Errors
///
/// Returns the database's error.
pub(super) async fn outlasting(boekjaar: &Boekjaar) -> laravel::Result<Vec<JournalEntryId>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    let candidates = db::query!(
        "SELECT e.id FROM journal_entries e
          WHERE e.vereniging_id = {vereniging} AND e.boekjaar_id = {id}
            AND (EXISTS (SELECT FROM documents d
                          WHERE d.vereniging_id = e.vereniging_id AND d.journal_entry_id = e.id
                            AND (d.current_open OR d.current_until IS NOT NULL))
                 OR EXISTS (SELECT FROM assets s
                              JOIN journal_lines l ON l.vereniging_id = s.vereniging_id AND l.id = s.journal_line_id
                             WHERE s.vereniging_id = e.vereniging_id
                               AND (l.journal_entry_id = e.id OR s.disposal_entry_id = e.id))
                 OR EXISTS (SELECT FROM asset_depreciations d
                             WHERE d.vereniging_id = e.vereniging_id AND d.journal_entry_id = e.id))
          ORDER BY e.id"
    )
    .select_as::<JournalEntryId>()
    .await?;
    let base = boekjaar.ends_on.checked_add(7.years())?;
    let mut outlasting = Vec::new();
    for entry in candidates {
        let entry = JournalEntry::query()
            .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::id.eq(entry))
            .first_or_fail()
            .await?;
        if Retention::of(&entry, boekjaar.ends_on)
            .await?
            .until
            .is_none_or(|until| until > base)
        {
            outlasting.push(entry.id);
        }
    }

    Ok(outlasting)
}

/// Sends the notices that are due for the kept entries of `vereniging`, one mail per day of
/// deletion, and deletes those whose day passed a week after their last notice.
///
/// # Errors
///
/// Returns the database's error.
pub(super) async fn keep_schedule(vereniging: VerenigingId, today: Date) -> laravel::Result<()> {
    let kept = KeptEntry::query()
        .filter(KeptEntry::vereniging_id.eq(vereniging))
        .order_by(KeptEntry::journal_entry_id)
        .get()
        .await?;
    let mut mailings: BTreeMap<Date, Vec<JournalEntryId>> = BTreeMap::new();
    let mut due = Vec::new();
    for row in kept {
        let entry = JournalEntry::query()
            .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::id.eq(row.journal_entry_id))
            .first_or_fail()
            .await?;
        let boekjaar = Boekjaar::query()
            .filter(Boekjaar::vereniging_id.eq(vereniging) & Boekjaar::id.eq(row.boekjaar_id))
            .first_or_fail()
            .await?;
        let Some(kept_until) = Retention::of(&entry, boekjaar.ends_on).await?.kept_until()? else {
            continue;
        };
        if Notice::ThreeMonths.due_on(kept_until)? > today {
            continue;
        }
        let sent = RetentionNotice::query()
            .filter(RetentionNotice::vereniging_id.eq(vereniging))
            .filter(RetentionNotice::journal_entry_id.eq(Some(entry.id)))
            .get()
            .await?;
        let mut new = false;
        for notice in Notice::ALL {
            if notice.due_on(kept_until)? <= today && !sent.iter().any(|sent| sent.notice == notice) {
                create!(RetentionNotice {
                    boekjaar_id: boekjaar.id,
                    journal_entry_id: Some(entry.id),
                    notice,
                    sent_on: today,
                })
                .await?;
                new = true;
            }
        }
        if new {
            mailings.entry(kept_until).or_default().push(entry.id);
        }
        // NOTE: docs/ARCHITECTURE.md 4.11: the bestuur always has a week after the last notice.
        let warned = sent.iter().any(|sent| {
            sent.notice == Notice::OneWeek && sent.sent_on.checked_add(7.days()).is_ok_and(|on| on <= today)
        });
        if today > kept_until && warned {
            due.push(entry.id);
        }
    }
    for (kept_until, entries) in mailings {
        KeptMailing {
            vereniging,
            entries,
            kept_until,
        }
        .dispatch()
        .await?;
    }
    if due.is_empty() {
        return Ok(());
    }
    let ids: Vec<i64> = due.iter().copied().map(i64::from).collect();
    let erased = db::query!(
        "SELECT outcome, coalesce(to_jsonb(document_ids), '[]') AS document_ids,
                coalesce(to_jsonb(bank_file_ids), '[]') AS bank_file_ids
           FROM erase_kept_entries(ARRAY(SELECT jsonb_array_elements_text({ids}::jsonb)::bigint), {today})"
    )
    .select_as::<Erased>()
    .await?
    .into_iter()
    .next()
    .or_abort(500)?;
    if erased.outcome != "erased" {
        return Ok(());
    }
    queue_files(vereniging, erased).await?;
    for entry in due {
        AuditRecord::write(None, AuditAction::KeptEntryDeleted, entry.into(), Some("retention")).await?;
    }

    Ok(())
}

/// The e-mail that tells the bestuur the documents of entries a deleted boekjaar kept are about
/// to be deleted.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.kept-retention")]
pub struct KeptMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    deleted_on: String,
    vereniging: String,
    entries: Vec<String>,
    link: String,
}

impl KeptMail {
    /// Writes the notice to the bestuur of `vereniging` that `entries` (each its number and its
    /// docRefs) go after `kept_until`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read or the date leaves the calendar.
    pub fn new(locale: Locale, vereniging: &str, entries: Vec<String>, kept_until: Date) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "kept_retention")?;
        let why = crate::mail::why(&t, "kept_retention")?.replace(":vereniging", vereniging);
        let deleted_on = kept_until.checked_add(1.day())?.to_string();
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging).replace(":date", &deleted_on),
            t,
            why,
            locale,
            deleted_on,
            vereniging: vereniging.to_owned(),
            entries,
            link: route!(exports::index)?,
        })
    }
}

/// The job that sends [`KeptMail`] to the penningmeester, the bestuur and the vereniging's role
/// address. It waits on the queue with ids only.
#[derive(Debug, Queueable)]
pub struct KeptMailing {
    pub vereniging: VerenigingId,
    pub entries: Vec<JournalEntryId>,
    pub kept_until: Date,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "boekjaar.kept_retention_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl KeptMailing {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let mails = vereniging
            .scope(async || {
                let mut entries = Vec::with_capacity(self.entries.len());
                for &id in &self.entries {
                    let Some(entry) = JournalEntry::query()
                        .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::id.eq(id))
                        .first()
                        .await?
                    else {
                        continue;
                    };
                    let boekjaar = Boekjaar::query()
                        .filter(Boekjaar::vereniging_id.eq(vereniging) & Boekjaar::id.eq(entry.boekjaar_id))
                        .first_or_fail()
                        .await?;
                    let refs: Vec<String> = Document::of_entry(&entry)
                        .await?
                        .iter()
                        .map(|document| format!("D{}", document.id))
                        .collect();
                    entries.push(format!("{} ({})", boekjaar.entry_number(entry.number), refs.join(", ")));
                }
                if entries.is_empty() {
                    return Ok(Vec::new());
                }
                let name = Vereniging::find_or_fail(vereniging).await?.name;
                let mut mails = Vec::new();
                for (person, locale) in mail_recipients(vereniging).await? {
                    mails.push((person, KeptMail::new(locale, &name, entries.clone(), self.kept_until)?));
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
