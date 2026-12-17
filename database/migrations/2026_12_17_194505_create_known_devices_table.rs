// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// A browser a user signed in from, as the SHA-256 of the user id and the random id in its cookie
// (ASVS 5.0 6.3.5; decision on #445). The schema builder has no row-level security.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("known_devices", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("user_id");
            table.binary("hash");
            table.timestamp_tz("last_used_at").use_current();
            table.unique(["vereniging_id", "user_id", "hash"]);
            table
                .foreign(["vereniging_id", "user_id"])
                .references("users", ["vereniging_id", "id"]);
            table.check("known_devices_hash_check", db::raw!("length(hash) = 32"));
        })
        .await?;
    tx.query(
        "ALTER TABLE known_devices ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
         CREATE POLICY vereniging ON known_devices USING (vereniging_id = current_vereniging());",
    )
    .unprepared()
    .await?;

    Ok(())
}
