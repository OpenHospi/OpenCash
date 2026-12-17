// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: docs/ARCHITECTURE.md 4.8 (owner, 2026-12-15): the floor of the buffer is a setting on the
// algemene reserve that warns; an amount in cents, none without a floor.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("verenigingen", |table| {
            table.big_integer("buffer_floor").nullable();
            table.check("verenigingen_buffer_floor_check", db::raw!("buffer_floor >= 0"));
        })
        .await
}
