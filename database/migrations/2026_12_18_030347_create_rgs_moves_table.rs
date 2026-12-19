// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

const RULES: &str = "
ALTER TABLE rgs_moves ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON rgs_moves USING (vereniging_id = current_vereniging());
";

// NOTE: docs/ARCHITECTURE.md 4.8 (owner, 2026-12-18 on #515): a new RGS release applies from the
// next boekjaar, so the penningmeester's confirmed codes wait here until that boekjaar opens, and
// an open boekjaar never mixes the codes of two releases.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rgs_moves", |table| {
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("account_id");
            table.text("to_version");
            table.text("to_code");
            table.boolean("to_bookable").default(true);
            table.primary(["vereniging_id", "account_id"]);
            table
                .foreign(["vereniging_id", "account_id"])
                .references("accounts", ["vereniging_id", "id"])
                .cascade_on_delete();
            table
                .foreign(["to_version", "to_code", "to_bookable"])
                .references("rgs_codes", ["version", "code", "bookable"]);
            table.check("rgs_moves_to_bookable_check", db::raw!("to_bookable"));
        })
        .await?;

    tx.query(RULES).unprepared().await.map(drop)
}
