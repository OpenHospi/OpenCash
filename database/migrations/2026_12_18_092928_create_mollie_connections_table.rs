// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security.
const RULES: &str = "
ALTER TABLE mollie_connections ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON mollie_connections USING (vereniging_id = current_vereniging());
";

// The vereniging's own Mollie account, connected through Mollie Connect (docs/ARCHITECTURE.md 5.1):
// its refresh token and organisation encrypted under the vereniging's key, one per vereniging.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("mollie_connections", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            // Encrypted as record `mollie_connections/<id>/refresh_token`.
            table.binary("refresh_token");
            // Encrypted as record `mollie_connections/<id>/organization`.
            table.binary("organization");
            table.foreign_id("connected_by").references("users");
            table.timestamp_tz("connected_at").use_current();
            // The Mollie website profile Congressus takes its payments through, which the
            // penningmeester marks; its payments settle Congressus invoices on Debiteuren.
            table.text("congressus_profile").nullable();
            // Who turned on booking Mollie's proposals without a click, and when; off when empty.
            table.foreign_id("automatic_by").nullable();
            table.timestamp_tz("automatic_at").nullable();
            table.unique(["vereniging_id"]);
            table
                .foreign(["vereniging_id", "automatic_by"])
                .references("users", ["vereniging_id", "id"]);
            table.check(
                "mollie_connections_automatic_check",
                db::raw!("(automatic_by IS NULL) = (automatic_at IS NULL)"),
            );
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
