// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::db::{self, Transaction};

// The wrapped key is OpenBao Transit ciphertext, so a plaintext key written by mistake is refused.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("data_keys", |table| {
            table
                .foreign_id("vereniging_id")
                .primary()
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.text("wrapped");
            table.check("data_keys_wrapped_check", db::raw!("wrapped LIKE 'vault:v%'"));
        })
        .await?;
    tx.query(
        "ALTER TABLE data_keys ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
         CREATE POLICY vereniging ON data_keys USING (vereniging_id = current_vereniging());",
    )
    .unprepared()
    .await?;

    Ok(())
}
