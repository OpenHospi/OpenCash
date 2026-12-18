// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security.
const RULES: &str = "
ALTER TABLE congressus_keys ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON congressus_keys USING (vereniging_id = current_vereniging());
";

// The Congressus API key a vereniging gave OpenCash (docs/ARCHITECTURE.md 4.4), encrypted under the
// vereniging's key, one per vereniging.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("congressus_keys", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            // Encrypted as record `congressus_keys/<id>/key`.
            table.binary("key");
            table.foreign_id("saved_by").references("users");
            table.timestamp_tz("saved_at").use_current();
            table.unique(["vereniging_id"]);
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
