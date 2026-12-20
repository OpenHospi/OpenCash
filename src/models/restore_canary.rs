// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The restore test's canary document: a synthetic document OpenCash keeps for itself, sealed as a
//! vereniging's document under its own data key, so the monthly restore test proves a restored
//! backup opens a document without opening a vereniging's.

use laravel::storage;

use crate::encryption::{self, CANARY_KEY};

/// The sealed canary, under the private disk as the documents are.
pub const FILE: &str = "restore-canary/original";
/// Its data key, wrapped by [`CANARY_KEY`].
pub const WRAPPED_KEY: &str = "restore-canary/key";
/// The record its associated data names after [`CANARY_KEY`].
pub const RECORD: &str = "original";

/// Makes the canary when it or its key is missing; an existing canary stays as it is.
///
/// # Errors
///
/// Returns the storage's error, and an [`encryption::KeyError`] when OpenBao fails.
// NOTE: owner decision of 2026-12-20 on the restore test: it decrypts this canary and never a
// vereniging's document (docs/ARCHITECTURE.md 4.11).
pub async fn ensure() -> laravel::Result<()> {
    if storage::exists(FILE).await? && storage::exists(WRAPPED_KEY).await? {
        return Ok(());
    }
    let (sealed, wrapped) = encryption::seal_canary(
        RECORD,
        format!("OpenCash restore canary, sealed under {CANARY_KEY}").as_bytes(),
    )
    .await?;
    storage::put(WRAPPED_KEY, wrapped).await?;

    storage::put(FILE, sealed).await
}
