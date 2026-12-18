// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// NOTE: decision on #554 (2026-12-18): the penningmeester enters the btw-id of a btw-plichtige
// vereniging. It is encrypted under the vereniging's key (docs/ARCHITECTURE.md 4.1), so the
// format is checked by the app, and the admin view never names the column.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("verenigingen", |table| {
            table.binary("btw_id").nullable();
        })
        .await
}
