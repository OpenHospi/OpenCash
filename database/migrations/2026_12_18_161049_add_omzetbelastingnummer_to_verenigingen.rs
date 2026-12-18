// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// NOTE: docs/ARCHITECTURE.md 4.7 (owner, 2026-12-15): the optional omzetbelastingnummer, encrypted
// under the vereniging's key as record `verenigingen/<id>/omzetbelastingnummer`, like the btw-id.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("verenigingen", |table| {
            table.binary("omzetbelastingnummer").nullable();
        })
        .await
}
