// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mails about a boekjaar or a document whose retention ends.

use laravel::mail::Mailable;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::time::civil::Date;
use serde_json::Value;

use crate::http::handlers::exports;
use crate::models::retention::{mail_recipients, possibly_open};
use crate::models::{
    Boekjaar, BoekjaarId, Document, JournalEntry, JournalEntryId, Locale, MailKind, Vereniging, VerenigingId, XafFile,
    XafFileId,
};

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
    /// docRefs) go on or after `deleted_from`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, vereniging: &str, entries: Vec<String>, deleted_from: Date) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "kept_retention")?;
        let why = crate::mail::why(&t, "kept_retention")?.replace(":vereniging", vereniging);
        let deleted_on = deleted_from.to_string();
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
    /// The first day the entries may be deleted.
    pub deleted_from: Date,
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
                    mails.push((
                        person,
                        KeptMail::new(locale, &name, entries.clone(), self.deleted_from)?,
                    ));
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
