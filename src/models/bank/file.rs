// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::storage;
use laravel::time::Timestamp;
use laravel::time::civil::Date;

use crate::encryption;
use crate::models::{AuditAction, AuditRecord, LedgerPolicy, User, UserId, VerenigingId};

super::super::id! {
    /// Identifies a kept bank statement file.
    BankFileId
}

/// The most bytes a kept file reads back: the largest upload, with room for the ciphertext's header
/// and tag.
const LIMIT: u64 = super::MAX_UPLOAD_BYTES + 1024;

/// An accepted statement upload, kept byte for byte for the archive and the full export
/// (docs/ARCHITECTURE.md 4.10 and 4.11). Its bytes sit encrypted in the file storage.
#[model(table = "bank_files")]
pub struct BankFile {
    pub id: BankFileId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub uploaded_by: UserId,
    #[default]
    pub uploaded_at: Timestamp,
    /// The first opening date of the file's statements.
    pub starts_on: Date,
    /// The last closing date of the file's statements.
    pub ends_on: Date,
}

impl BankFile {
    /// Keeps an accepted upload of `actor`, encrypted under the vereniging's key.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](crate::encryption::KeyError), the database's error and the error of
    /// the file storage.
    // NOTE: BW 2:10 lid 4 and AWR art. 52 lid 5: the file is kept as it came, so the export
    // gives the bank's own record next to what OpenCash read from it.
    pub(super) async fn keep(actor: &User, starts_on: Date, ends_on: Date, bytes: &[u8]) -> laravel::Result<Self> {
        // The id comes first, because it is bound into the ciphertext.
        let id = db::query!("SELECT nextval('bank_files_id_seq')")
            .scalar::<BankFileId>()
            .await?
            .or_abort(500)?;
        let file = create!(BankFile {
            id,
            vereniging_id: actor.vereniging_id,
            uploaded_by: actor.id,
            starts_on,
            ends_on,
        })
        .await?;
        let sealed = encryption::encrypt(
            file.vereniging_id,
            &encryption::record("bank_files", id, "original"),
            bytes,
        )
        .await?;
        storage::put(&file.path(), sealed).await?;
        AuditRecord::write(Some(actor.id), AuditAction::BankFileKept, id.into(), None).await?;

        Ok(file)
    }

    /// Lists the kept statement files of the vereniging of `user`, who reads the books, the first
    /// uploaded first.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `user` may not read the books, and the database's error.
    pub async fn of(user: &User) -> laravel::Result<Vec<Self>> {
        user.authorize(LedgerPolicy::view, ()).await?;
        Self::query()
            .filter(Self::vereniging_id.eq(user.vereniging_id))
            .order_by(Self::id)
            .get()
            .await
    }

    /// Decrypts the file as the bank wrote it.
    ///
    /// # Errors
    ///
    /// Returns the error of the file storage and a [`KeyError`](crate::encryption::KeyError).
    pub async fn original(&self) -> laravel::Result<Vec<u8>> {
        let sealed = storage::get_with_limit(&self.path(), LIMIT).await?;

        encryption::decrypt(
            self.vereniging_id,
            &encryption::record("bank_files", self.id, "original"),
            &sealed,
        )
        .await
    }

    /// Moves the stored file to the vereniging's current data key during a data key replacement,
    /// and says whether it moved.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](crate::encryption::KeyError) for a file neither data key opens, and
    /// the storage's error.
    pub(crate) async fn reencrypt(&self) -> laravel::Result<bool> {
        let sealed = storage::get_with_limit(&self.path(), LIMIT).await?;
        let Some(resealed) = encryption::reseal(
            self.vereniging_id,
            &encryption::record("bank_files", self.id, "original"),
            &sealed,
        )
        .await?
        else {
            return Ok(false);
        };
        storage::put(&self.path(), resealed).await?;

        Ok(true)
    }

    fn path(&self) -> String {
        format!("bank_files/{}/{}/original", self.vereniging_id, self.id)
    }
}
