// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: AVG art. 9 lid 2 onder a and d, UAVG art. 22 lid 2 onder a and c; #607: whether membership
// reveals a special category, and the ground a bestuurslid recorded with who and when.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("verenigingen", |table| {
            table.boolean("special_categories").default(false);
            table.text("art9_ground").nullable();
            table
                .foreign_id("art9_recorded_by")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamp_tz("art9_recorded_at").nullable();
            table.check(
                "verenigingen_art9_ground_check",
                db::raw!("art9_ground IN ('vereniging', 'consent')"),
            );
            table.check(
                "verenigingen_art9_recorded_check",
                db::raw!("(art9_ground IS NULL) = (art9_recorded_at IS NULL)"),
            );
        })
        .await
}
