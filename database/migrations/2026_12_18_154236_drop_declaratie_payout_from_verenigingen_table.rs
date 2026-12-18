// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// NOTE: decision on #131 (2026-12-18): the payment file follows the bank of the paying account,
// so the vereniging-wide choice goes; PostgreSQL drops its check with the column.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("verenigingen", |table| {
            table.drop_column("declaratie_payout");
        })
        .await
}
