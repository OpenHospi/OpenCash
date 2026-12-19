// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: docs/ARCHITECTURE.md 4.9 (owner, 2026-12-19, #853): the penningmeester records a
// bestuurswissel with the date of the ALV; OpenCash decides nothing else about it.
const RULES: &str = "
ALTER TABLE bestuurswissels ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON bestuurswissels USING (vereniging_id = current_vereniging());
REVOKE UPDATE, DELETE ON bestuurswissels FROM opencash;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("bestuurswissels", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.date("alv_on");
            table.foreign_id("recorded_by");
            table.timestamp_tz("recorded_at").use_current();
            table
                .foreign(["vereniging_id", "recorded_by"])
                .references("users", ["vereniging_id", "id"]);
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
