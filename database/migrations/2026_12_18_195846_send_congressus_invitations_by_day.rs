// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// The day the mail of an invitation from the Congressus member list goes out; a day holds at most
// the vereniging's daily number, so the rest waits for the next (docs/ARCHITECTURE.md 4.4, #709).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("invitations", |table| {
            table.date("mailed_on").nullable();
            table.index(["vereniging_id", "mailed_on"]);
        })
        .await?;

    Ok(())
}
