// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The wrapped key is OpenBao Transit ciphertext, so a plaintext key written by mistake is refused.
// `retiring` holds the data key a replacement is moving away from, since `retiring_since`, until
// every field left it.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("data_keys", |table| {
            table
                .foreign_id("vereniging_id")
                .primary()
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.text("wrapped");
            table.text("retiring").nullable();
            table.timestamp_tz("retiring_since").nullable();
            table.check("data_keys_wrapped_check", db::raw!("wrapped LIKE 'vault:v%'"));
            table.check("data_keys_retiring_check", db::raw!("retiring LIKE 'vault:v%'"));
            table.check(
                "data_keys_retiring_since_check",
                db::raw!("(retiring IS NULL) = (retiring_since IS NULL)"),
            );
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
