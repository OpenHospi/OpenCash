// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The notices of the stichting's bestuur to the verenigingen: a data breach, a new sub-processor,
//! a new version of the verwerkersovereenkomst, the end of OpenCash, the yearly security summary.
//! The admin writes one; the app sends it inside each vereniging's own scope to every holder of
//! the penningmeester and bestuur roles and to the role address, so the admin never sees an
//! address (docs/ARCHITECTURE.md 4.1 and 4.13).

use laravel::db;
use laravel::mail::Mailable;
use laravel::model::model;
use laravel::queue::{Queueable, job};
use serde_json::Value;

use crate::http::handlers::language::Locale;
use crate::models::{AdminNotice, MailKind, Role, RoleKind, User, Vereniging, VerenigingId};

/// Marks that a notice was handed to the queue for a vereniging, so the next run hands it on once.
#[model(table = "notice_mailings")]
struct NoticeMailing {
    id: i64,
    notice_id: i64,
    #[default]
    vereniging_id: VerenigingId,
}

/// Hands every notice that is still due to the queue, one job per vereniging. A job queued twice
/// sends nothing twice, because each recipient is a row of its own.
///
/// # Errors
///
/// Returns the database's or the queue's error; the next run hands on what failed.
pub async fn send_due() -> laravel::Result<()> {
    let due = db::query!("SELECT notice_id, vereniging_id FROM admin_notices_due()")
        .select_as::<(i64, VerenigingId)>()
        .await?;
    for (notice, vereniging) in due {
        NoticeMailingJob { notice, vereniging }.dispatch().await?;
        vereniging
            .scope(async || {
                db::query!("INSERT INTO notice_mailings (notice_id) VALUES ({notice}) ON CONFLICT DO NOTHING")
                    .statement()
                    .await
                    .map(drop)
            })
            .await?;
    }

    Ok(())
}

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
                let holders = Role::current()
                    .filter(Role::vereniging_id.eq(vereniging))
                    .filter(Role::kind.is_in([RoleKind::Penningmeester, RoleKind::Bestuur]))
                    .select_column(Role::user_id);
                let users = User::query()
                    .filter(User::vereniging_id.eq(vereniging))
                    .filter(User::id.is_in(holders))
                    .get()
                    .await?;
                let mut recipients = Vec::with_capacity(users.len() + 1);
                for user in &users {
                    let mail = NoticeMail::new(user.language().await?, &found.name, &notice)?;
                    recipients.push((Some(user.id), user.person().await?.email, mail));
                }
                // NOTE: verwerkersovereenkomst artikel 12 and 19: the role address hears it too.
                if let Some(email) = found.decrypt_role_address().await? {
                    recipients.push((None, email, NoticeMail::new(Locale::default(), &found.name, &notice)?));
                }

                Ok(recipients)
            })
            .await?;
        let notice = self.notice;
        for (user, email, notice_mail) in recipients {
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
                    match MailKind::AdminNotice.to(email.as_str()).await? {
                        Some(mail) => mail.send(notice_mail).await.map(drop),
                        None => Ok(()),
                    }
                })
                .await?;
        }

        Ok(())
    }
}
