// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use aws_lc_rs::digest;
use laravel::auth::{Authorizable, policy};
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::config::signup::KvkExtractTrust;
use crate::kvk::extract::{self, Extract, Outcome};
use crate::mail::TeamKvkExtractNotice;
use crate::models::{
    AuditAction, AuditRecord, KvkNumberRequest, User, UserId, Vereniging, VerenigingId, VerenigingStatus,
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
/// waits for the review of its signup with a KvK number or of the KvK number it asks for later, while
/// no extract of that number has moved it up yet.
pub struct KvkExtractPolicy;

#[policy]
impl KvkExtractPolicy {
    /// Allows a bestuurslid while the extract can still move the application up.
    pub async fn upload(user: &User) -> laravel::Result<bool> {
        let role = user.role().await?;
        if !role.is_some_and(|role| role.kind.is_bestuur()) {
            return Ok(false);
        }
        let Some(number) = KvkExtract::number_in_review(user.vereniging_id).await? else {
            return Ok(false);
        };

        Ok(KvkExtract::of(user.vereniging_id)
            .await?
            .is_none_or(|extract| !extract.moves_up() || extract.kvk_number.as_ref() != Some(&number)))
    }
}

impl KvkExtract {
    /// Tells whether this check puts the application at the front of the review queue: a passed
    /// extract that names its uploader as bestuurder.
    #[must_use]
    pub fn moves_up(&self) -> bool {
        self.outcome == Outcome::Passed && self.uploader_is_bestuurder == Some(true)
    }

    /// Returns the KvK number of `vereniging` the team reviews: the one of a signup that waits, or
    /// the one the vereniging asks for later (#1205).
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn number_in_review(vereniging: VerenigingId) -> laravel::Result<Option<String>> {
        let vereniging = Vereniging::find_or_fail(vereniging).await?;
        match vereniging.kvk_number {
            Some(number) => Ok((vereniging.status == VerenigingStatus::Pending).then_some(number)),
            None => Ok(KvkNumberRequest::open(vereniging.id)
                .await?
                .map(|request| request.kvk_number)),
        }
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
        let kvk_number = Self::number_in_review(actor.vereniging_id).await?.or_abort(403)?;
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
