// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// NOTE: #667 (owner, 2026-12-18): the art. 9 ground is the vereniging's own responsibility as
// controller, so OpenCash keeps no flag or ground; PostgreSQL drops the columns' checks and key with them.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("verenigingen", |table| {
            table.drop_column([
                "special_categories",
                "art9_ground",
                "art9_recorded_by",
                "art9_recorded_at",
            ]);
        })
        .await
}
