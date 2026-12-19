// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use aws_lc_rs::digest;
use laravel::auth::{Authorizable, policy};
use laravel::mail::Mailable;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;
use serde_json::Value;

use crate::config::admin::AdminDashboard;
use crate::config::signup::KvkExtractTrust;
use crate::http::handlers::language::Locale;
use crate::kvk::extract::{self, Extract, Outcome};
use crate::models::{
    AuditAction, AuditRecord, MailKind, RoleKind, Signup, User, UserId, Vereniging, VerenigingId, VerenigingStatus,
};

/// What the check of the KvK extract a bestuurslid uploaded found (`docs/ARCHITECTURE.md` 4.3).
/// A vereniging has at most one; a new upload replaces it. The PDF itself is never kept.
#[model(table = "kvk_extracts")]
pub struct KvkExtract {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub outcome: Outcome,
    pub kvk_number: Option<String>,
    /// The name of the legal entity on the extract.
    pub name: Option<String>,
    pub rechtsvorm: Option<String>,
    /// The time of the timestamp on the seal, which is when the KvK made the extract.
    pub signed_at: Option<Timestamp>,
    pub signer_serial: Option<String>,
    pub signer_issuer: Option<String>,
    /// The SHA-256 of the uploaded file, in hex.
    pub sha256: String,
    pub uploader_is_bestuurder: Option<bool>,
    pub uploaded_by: UserId,
    #[default]
    pub checked_at: Timestamp,
}

/// Who may upload the KvK extract: the penningmeester or another bestuurslid of a vereniging that
/// waits for its review, has a KvK number and no extract has moved its application up yet.
pub struct KvkExtractPolicy;

#[policy]
impl KvkExtractPolicy {
    /// Allows a bestuurslid while the extract can still move the application up.
    pub async fn upload(user: &User) -> laravel::Result<bool> {
        let role = user.role().await?;
        if !role.is_some_and(|role| matches!(role.kind, RoleKind::Penningmeester | RoleKind::Bestuur)) {
            return Ok(false);
        }
        let vereniging = Vereniging::find_or_fail(user.vereniging_id).await?;
        if vereniging.status != VerenigingStatus::Pending || vereniging.kvk_number.is_none() {
            return Ok(false);
        }

        Ok(KvkExtract::of(user.vereniging_id)
            .await?
            .is_none_or(|extract| !extract.moves_up()))
    }
}

impl KvkExtract {
    /// Tells whether this check puts the application at the front of the review queue: a passed
    /// extract that names its uploader as bestuurder.
    #[must_use]
    pub fn moves_up(&self) -> bool {
        self.outcome == Outcome::Passed && self.uploader_is_bestuurder == Some(true)
    }

    /// Returns what the last check of `vereniging`'s extract found.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn of(vereniging: VerenigingId) -> laravel::Result<Option<Self>> {
        Self::query().filter(Self::vereniging_id.eq(vereniging)).first().await
    }

    /// Checks `pdf` as the KvK extract of `actor`'s vereniging and keeps what the check found, with
    /// an audit record. The PDF is read in memory and dropped.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may upload, an error when the trusted list does not load or
    /// the person fields do not decrypt, and the database's error.
    pub async fn check(actor: &User, pdf: Vec<u8>, trust: &KvkExtractTrust, source: &str) -> laravel::Result<Self> {
        actor.authorize(KvkExtractPolicy::upload, ()).await?;
        let vereniging = Vereniging::find_or_fail(actor.vereniging_id).await?;
        let kvk_number = vereniging.kvk_number.or_abort(403)?;
        let anchor = extract::anchor(trust.trusted_list.as_deref())?;
        let sha256: String = digest::digest(&digest::SHA256, &pdf)
            .as_ref()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let uploader = actor.person().await?.name;
        let found = extract::check(pdf, anchor, &kvk_number, &uploader, laravel::now().timestamp()).await?;
        let checked = Self::keep(actor, found, sha256).await?;
        AuditRecord::write(Some(actor.id), AuditAction::KvkExtractChecked, checked.id, Some(source)).await?;
        // NOTE: #726 (owner, 2026-12-18): the check stands, so a notice the queue refuses is
        // reported and never fails the upload.
        if checked.moves_up()
            && let Err(error) = TeamKvkExtractNotice::queue(actor.vereniging_id).await
        {
            laravel::report(error);
        }

        Ok(checked)
    }

    async fn keep(actor: &User, found: Extract, sha256: String) -> laravel::Result<Self> {
        let existing = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id))
            .lock_for_update()
            .first()
            .await?;
        match existing {
            Some(mut existing) => {
                update!(existing {
                    outcome: found.outcome,
                    kvk_number: found.kvk_number,
                    name: found.name,
                    rechtsvorm: found.rechtsvorm,
                    signed_at: found.signed_at,
                    signer_serial: found.signer_serial,
                    signer_issuer: found.signer_issuer,
                    sha256,
                    uploader_is_bestuurder: found.uploader_is_bestuurder,
                    uploaded_by: actor.id,
                    checked_at: laravel::now().timestamp(),
                })
                .await?;
                Ok(existing)
            }
            None => {
                create!(KvkExtract {
                    outcome: found.outcome,
                    kvk_number: found.kvk_number,
                    name: found.name,
                    rechtsvorm: found.rechtsvorm,
                    signed_at: found.signed_at,
                    signer_serial: found.signer_serial,
                    signer_issuer: found.signer_issuer,
                    sha256,
                    uploader_is_bestuurder: found.uploader_is_bestuurder,
                    uploaded_by: actor.id,
                })
                .await
            }
        }
    }
}

/// The e-mail that tells the OpenCash team a pending vereniging's KvK extract passed, so its
/// application moved up the queue: the name and plaats the admin dashboard shows, nothing else.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.team-kvk-extract")]
pub struct TeamKvkExtractMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    pub vereniging: String,
    city: String,
    link: String,
}

impl TeamKvkExtractMail {
    /// Writes the notice that the extract of `vereniging` from `city` passed, with a `link` to it
    /// in the admin dashboard.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, vereniging: &str, city: &str, link: String) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "team_kvk_extract")?;
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            why: crate::mail::why(&t, "team_kvk_extract")?,
            locale,
            vereniging: vereniging.to_owned(),
            city: city.to_owned(),
            link,
            t,
        })
    }
}

/// The job that sends [`TeamKvkExtractMail`] to the team's address. It waits on the queue with
/// the vereniging's id only and reads the rest when it runs.
#[derive(Debug, Queueable)]
pub struct TeamKvkExtractNotice {
    pub vereniging: VerenigingId,
}

impl TeamKvkExtractNotice {
    /// Queues the notice of a passed extract, when the team's address is set.
    ///
    /// # Errors
    ///
    /// Returns the queue's error.
    pub async fn queue(vereniging: VerenigingId) -> laravel::Result<()> {
        if laravel::config().section::<AdminDashboard>().notify_address().is_none() {
            return Ok(());
        }
        Self { vereniging }.dispatch().await.map(drop)
    }
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery); a
// retry reads again and sends once more, and writes nothing.
#[job(name = "kvk_extract.team_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl TeamKvkExtractNotice {
    async fn handle(self) -> laravel::Result<()> {
        let config = laravel::config();
        let Some(address) = config.section::<AdminDashboard>().notify_address() else {
            return Ok(());
        };
        let id = self.vereniging;
        let (name, signup) = id
            .scope(async || {
                Ok((
                    Vereniging::find_or_fail(id).await?.name,
                    Signup::find_or_fail(id).await?,
                ))
            })
            .await?;
        let link = route!(crate::http::handlers::admin::verenigingen::show, id)?;
        let notice = TeamKvkExtractMail::new(Locale::Nl, &name, &signup.city, link)?;
        match MailKind::TeamKvkExtractNotice.to(address).await? {
            Some(mail) => mail.send(notice).await.map(drop),
            None => Ok(()),
        }
    }
}
