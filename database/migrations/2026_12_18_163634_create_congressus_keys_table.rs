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
            // How the last daily sync of the sale invoices ended (docs/ARCHITECTURE.md 4.4, #697).
            table.text("sync_outcome").nullable();
            table.timestamp_tz("synced_at").nullable();
            table.timestamp_tz("sync_attempted_at").nullable();
            // When a sync last read every invoice of the open boekjaren, not only the changed ones.
            table.timestamp_tz("swept_at").nullable();
            table.jsonb("refused").default(db::raw!("'[]'::jsonb"));
            table.unique(["vereniging_id"]);
            table.check(
                "congressus_keys_sync_outcome_check",
                db::raw!("sync_outcome IN ('synced', 'expired', 'refused', 'no_financial_module', 'unreachable', 'too_long')"),
            );
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
