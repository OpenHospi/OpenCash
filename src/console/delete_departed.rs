// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;
use laravel::console::{Console, command};

use crate::config::services::OpenBao;
use crate::encryption::{KeyError, renew_token};
use crate::models::Vereniging;

/// Delete every vereniging whose read-only days have passed, its key first, at most three a day.
// NOTE: decision 4 on #759 and #809, docs/ARCHITECTURE.md 4.14: only this command holds the token
// that deletes a key, and opencash-key-deletion.service runs it daily as its own system user; a
// capped or failed run fails the unit, which mails the team. Each run renews the periodic token.
#[command("vereniging:delete-departed")]
async fn delete_departed(bao: Section<OpenBao>, console: &mut Console) -> laravel::Result<()> {
    let token = bao.deletion_token.as_deref().ok_or(KeyError::NoDeletionToken)?;
    renew_token(&bao.address, token).await?;
    Vereniging::delete_departed().await?;
    console.success("Every vereniging due is deleted.");

    Ok(())
}
