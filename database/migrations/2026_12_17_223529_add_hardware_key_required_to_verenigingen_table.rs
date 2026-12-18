// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// NOTE: decision on #444 (2026-12-17): the penningmeester requires a passkey that cannot be backed
// up of every role that reads the whole ledger; off until switched on.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("verenigingen", |table| {
            table.boolean("hardware_key_required").default(false);
        })
        .await
}
