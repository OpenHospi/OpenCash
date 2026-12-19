// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The deletion of a vereniging that left OpenCash, and the record of a vereffening that ended
//! (docs/ARCHITECTURE.md 4.11). A person of the OpenCash team runs both; nothing deletes by itself.

use laravel::console::{Console, command};
use laravel::db;
use laravel::prelude::*;
use laravel::storage;
use laravel::time::civil::Date;

use crate::config::database::MIGRATIONS_CONNECTION;
use crate::encryption::{self, KeyError};
use crate::models::{AdminAction, AdminAuditRecord, MailKind, MollieConnection, Vereniging, VerenigingId, today};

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

/// Delete a vereniging that left: its key first, then every row, session and queued job, then the
/// confirmation for when its backups expire, then its documents. Run it again after restoring a
/// backup made before the deletion, or when the documents were not all deleted.
#[command("vereniging:delete")]
async fn delete_vereniging(
    /// The id of the vereniging.
    vereniging: VerenigingId,
    console: &mut Console,
) -> laravel::Result<u8> {
    // NOTE: docs/ARCHITECTURE.md 4.11 and 4.14 (owner, 2026-12-15): a person starts the deletion
    // and never while an order to preserve data runs; the person checks that, not the software. The
    // stichting's bestuur records the start on the admin dashboard, and whoever runs this asks again.
    let started = db::using_connection(
        MIGRATIONS_CONNECTION,
        AdminAuditRecord::query()
            .filter(AdminAuditRecord::vereniging_id.eq(vereniging))
            .filter(AdminAuditRecord::action.eq(AdminAction::DeletionStarted))
            .order_by(AdminAuditRecord::at.desc())
            .first(),
    )
    .await?;
    let Some(found) = vereniging.scope(async || Vereniging::find(vereniging).await).await? else {
        // A run whose rows went before its documents did finishes the documents.
        if started.is_none() {
            console.error(format!("Vereniging `{vereniging}` does not exist."));
            return Ok(1);
        }
        delete_documents(vereniging).await?;
        console.success(format!(
            "Vereniging `{vereniging}` was deleted already; its documents are gone now too."
        ));
        return Ok(0);
    };
    let today = today()?;
    let (Some(read_only_from), Some(from)) = (found.read_only_from(), found.deletable_from()) else {
        console.error(format!("Vereniging `{vereniging}` has not left OpenCash."));
        return Ok(1);
    };
    if from > today {
        console.error(format!(
            "Vereniging `{vereniging}` can still download its export; delete it from {from}."
        ));
        return Ok(1);
    }
    // NOTE: OWASP ASVS 5.0 2.3.1: a start recorded before the vereniging left belongs to no exit.
    let recorded_on = started
        .as_ref()
        .map(|record| record.at.in_tz("Europe/Amsterdam").map(|at| at.date()))
        .transpose()?;
    if !recorded_on.is_some_and(|on| on >= read_only_from) {
        console.error(format!(
            "The bestuur has not started the deletion of vereniging `{vereniging}` on the admin dashboard since it left."
        ));
        return Ok(1);
    }
    let held = db::using_connection(
        MIGRATIONS_CONNECTION,
        db::query!("SELECT vereniging_held({vereniging})").scalar::<bool>(),
    )
    .await?;
    if held == Some(true) {
        console.error(format!(
            "The bestuur recorded an order to preserve the data of vereniging `{vereniging}`; lift it first."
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
    let read = vereniging
        .scope(async || Ok((found.deletion_recipients().await?, found.addresses().await?)))
        .await;
    let (recipients, addresses) = match read {
        Ok(read) => read,
        Err(error) if error.is::<KeyError>() => {
            console.warn(
                "The key is gone, so the addresses no longer decrypt: this run queues no confirmation and finds no queued mail by address.",
            );
            Default::default()
        }
        Err(error) => return Err(error),
    };

    // NOTE: docs/ARCHITECTURE.md 5.1: OpenCash's access to the vereniging's Mollie account ends
    // with it; the refresh token decrypts only while the key exists.
    let ended = vereniging
        .scope(async || MollieConnection::end_unattended(vereniging, "vereniging:delete").await)
        .await;
    match ended {
        Err(error) if error.is::<KeyError>() => console.warn(
            "The key is gone, so the Mollie token no longer decrypts: the vereniging revokes OpenCash in its Mollie dashboard.",
        ),
        ended => ended?,
    }
    // NOTE: verwerkersovereenkomst art. 16 lid 2: the key goes first, so whatever a later step
    // leaves behind no longer decrypts.
    encryption::delete_key(vereniging, &token).await?;
    db::using_connection(
        MIGRATIONS_CONNECTION,
        vereniging.scope(async || Vereniging::erase(vereniging, &addresses).await),
    )
    .await?;

    // NOTE: docs/ARCHITECTURE.md 4.11 and AVG art. 28 lid 3 onder g: deleted means the last backup
    // expired too, 35 days on; the queue keeps each mail encrypted with the application key.
    let told = recipients.len();
    for (person, mail) in recipients {
        if let Some(pending) = MailKind::DeletionConfirmed.to(&person).await? {
            pending.queue(mail).delay(BACKUP_DAYS.days()).await?;
        }
    }
    delete_documents(vereniging).await?;
    let backups_gone = today.checked_add(BACKUP_DAYS.days())?;
    console.success(format!(
        "Vereniging `{vereniging}` is deleted. Its backups expire by {backups_gone}, when {told} people get the confirmation; run this command again if a backup is restored before then."
    ));

    Ok(0)
}

/// Deletes the documents and bank files of a vereniging from the storage.
async fn delete_documents(vereniging: VerenigingId) -> laravel::Result<()> {
    for folder in ["documents", "bank_files"] {
        storage::delete_directory(&format!("{folder}/{vereniging}")).await?;
    }

    Ok(())
}
