// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The deletion of a vereniging that left OpenCash, and the record of a vereffening that ended
//! (docs/ARCHITECTURE.md 4.11). A person of the OpenCash team runs both; nothing deletes by itself.

use laravel::console::{Console, command};
use laravel::db;
use laravel::mail;
use laravel::prelude::*;
use laravel::storage;
use laravel::time::civil::Date;

use crate::config::database::MIGRATIONS_CONNECTION;
use crate::encryption::{self, KeyError};
use crate::models::{AdminAction, AdminAuditRecord, Vereniging, VerenigingId, today};

/// Record the day the vereffening of a dissolved vereniging ended; the 90 days of its export start
/// the day after.
#[command("vereniging:liquidated")]
async fn liquidated(
    /// The id of the vereniging.
    vereniging: VerenigingId,
    /// The day the vereffenaar reported the vereffening ended, or the handelsregister shows the
    /// vereniging no longer exists (for example 2027-03-31).
    ended_on: Date,
    console: &mut Console,
) -> laravel::Result<()> {
    vereniging
        .scope(async || Vereniging::liquidated(vereniging, ended_on, "vereniging:liquidated").await)
        .await?;
    console.success(format!(
        "The vereffening of vereniging `{vereniging}` ended on {ended_on}; it reads only from the day after."
    ));

    Ok(())
}

/// The days until the last backup that holds a deleted vereniging expires.
const BACKUP_DAYS: i64 = 35;

/// Delete a vereniging that left: its key first, then every row, session and document, and queue
/// the confirmation for when its backups expire. Run it again after restoring a backup made before
/// the deletion.
#[command("vereniging:delete")]
async fn delete_vereniging(
    /// The id of the vereniging.
    vereniging: VerenigingId,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(found) = vereniging.scope(async || Vereniging::find(vereniging).await).await? else {
        console.error(format!("Vereniging `{vereniging}` does not exist."));
        return Ok(1);
    };
    let today = today()?;
    match found.deletable_from() {
        Some(from) if from <= today => {}
        Some(from) => {
            console.error(format!(
                "Vereniging `{vereniging}` can still download its export; delete it from {from}."
            ));
            return Ok(1);
        }
        None => {
            console.error(format!("Vereniging `{vereniging}` has not left OpenCash."));
            return Ok(1);
        }
    }
    // NOTE: docs/ARCHITECTURE.md 4.11 and 4.14 (owner, 2026-12-15): a person starts the deletion
    // and never while an order to preserve data runs; the person checks that, not the software. The
    // stichting's bestuur records the start on the admin dashboard, and whoever runs this asks again.
    let started = db::using_connection(
        MIGRATIONS_CONNECTION,
        AdminAuditRecord::query()
            .filter(AdminAuditRecord::vereniging_id.eq(vereniging))
            .filter(AdminAuditRecord::action.eq(AdminAction::DeletionStarted))
            .first(),
    )
    .await?;
    if started.is_none() {
        console.error(format!(
            "The bestuur has not started the deletion of vereniging `{vereniging}` on the admin dashboard."
        ));
        return Ok(1);
    }
    let checked = console
        .confirm(format!(
            "Did you check that no order to preserve data runs for vereniging `{vereniging}`?"
        ))
        .default(false)
        .await?;
    if !checked {
        console.error(format!("Vereniging `{vereniging}` was not deleted."));
        return Ok(1);
    }
    let token = console
        .password("The one-off OpenBao token that may delete this vereniging's key")
        .required(true)
        .await?;

    // A run after a restored backup finds the key gone, and with it the addresses.
    let recipients = match vereniging.scope(async || found.deletion_recipients().await).await {
        Ok(recipients) => recipients,
        Err(error) if error.is::<KeyError>() => {
            console.warn("The key is gone, so the addresses no longer decrypt and this run queues no confirmation.");
            Vec::new()
        }
        Err(error) => return Err(error),
    };

    // NOTE: verwerkersovereenkomst art. 16 lid 2: the key goes first, so whatever a later step
    // leaves behind no longer decrypts.
    encryption::delete_key(vereniging, &token).await?;
    db::using_connection(
        MIGRATIONS_CONNECTION,
        vereniging.scope(async || Vereniging::erase(vereniging).await),
    )
    .await?;
    for folder in ["documents", "bank_files"] {
        storage::delete_directory(&format!("{folder}/{vereniging}")).await?;
    }

    // NOTE: docs/ARCHITECTURE.md 4.11 and AVG art. 28 lid 3 onder g: deleted means the last backup
    // expired too, 35 days on; the queue keeps each mail encrypted with the application key.
    let told = recipients.len();
    for (person, mail) in recipients {
        mail::to(&person).queue(mail).delay(BACKUP_DAYS.days()).await?;
    }
    let backups_gone = today.checked_add(BACKUP_DAYS.days())?;
    console.success(format!(
        "Vereniging `{vereniging}` is deleted. Its backups expire by {backups_gone}, when {told} people get the confirmation; run this command again if a backup is restored before then."
    ));

    Ok(0)
}
