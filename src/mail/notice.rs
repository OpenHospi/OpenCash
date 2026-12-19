// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mail of a notice the stichting's bestuur sends to the verenigingen.

use laravel::db;
use laravel::mail::Mailable;
use laravel::queue::{Queueable, job};
use serde_json::Value;

use crate::models::{AdminNotice, Locale, MailKind, RoleKind, Vereniging, VerenigingId};

/// The notice as each recipient reads it: the text the stichting's bestuur wrote, framed in the
/// recipient's language.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.notice")]
pub struct NoticeMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    vereniging: String,
    paragraphs: Vec<String>,
}

impl NoticeMail {
    /// Writes `notice` to a recipient of `vereniging` in `locale`; each blank line of its text
    /// starts a paragraph.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, vereniging: &str, notice: &AdminNotice) -> laravel::Result<Self> {
        let (t, _) = crate::mail::strings(locale, "notice")?;
        let why = crate::mail::why(&t, "notice")?.replace(":vereniging", vereniging);
        Ok(Self {
            subject: notice.subject.clone(),
            t,
            why,
            locale,
            vereniging: vereniging.to_owned(),
            paragraphs: notice
                .body
                .split("\n\n")
                .map(str::trim)
                .filter(|paragraph| !paragraph.is_empty())
                .map(str::to_owned)
                .collect(),
        })
    }
}

/// The job that sends a notice to the role holders and the role address of one vereniging. It
/// waits on the queue with the notice's id and the vereniging's id only.
#[derive(Debug, Queueable)]
pub struct NoticeMailingJob {
    pub notice: i64,
    pub vereniging: VerenigingId,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). Each
// recipient is claimed and mailed in one transaction, so a retry mails only those not yet reached.
#[job(name = "vereniging.admin_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl NoticeMailingJob {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let Some(notice) = AdminNotice::find(self.notice).await? else {
            return Ok(());
        };
        let recipients = vereniging
            .scope(async || {
                // A vereniging deleted since the notice was written gets nothing.
                let Some(found) = Vereniging::find(vereniging).await? else {
                    return Ok(Vec::new());
                };
                let mut recipients = Vec::new();
                for recipient in found.notice_recipients(&RoleKind::BESTUUR).await? {
                    let mail = NoticeMail::new(recipient.locale, &found.name, &notice)?;
                    recipients.push((recipient.user, recipient.address, mail));
                }

                Ok(recipients)
            })
            .await?;
        let notice = self.notice;
        for (user, address, notice_mail) in recipients {
            vereniging
                .scope(async || {
                    let claimed = db::query!(
                        "INSERT INTO notice_deliveries (notice_id, user_id) VALUES ({notice}, {user})
                         ON CONFLICT DO NOTHING RETURNING id"
                    )
                    .select_as::<i64>()
                    .await?;
                    if claimed.is_empty() {
                        return Ok(());
                    }
                    match MailKind::AdminNotice.to(address).await? {
                        Some(mail) => mail.send(notice_mail).await.map(drop),
                        None => Ok(()),
                    }
                })
                .await?;
        }

        Ok(())
    }
}
