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
            // The webhook subscription that starts the pull sooner, and its signing secret,
            // encrypted as record `mollie_connections/<id>/webhook_secret`.
            table.text("webhook_id").nullable();
            table.binary("webhook_secret").nullable();
            table.check(
                "mollie_connections_webhook_check",
                db::raw!("(webhook_id IS NULL) = (webhook_secret IS NULL) AND (webhook_secret IS NULL OR (length(webhook_secret) > 29 AND get_byte(webhook_secret, 0) = 1))"),
            );
            table.unique(["vereniging_id"]);
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
