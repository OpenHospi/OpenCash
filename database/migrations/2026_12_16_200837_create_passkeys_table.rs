// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// A passkey is encrypted like a person field; `credential` is the SHA-256 of its credential id, which
// finds it and keeps one authenticator credential in one account (WebAuthn Level 3, 7.1 step 26).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("passkeys", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("user_id");
            table.binary("credential").unique();
            table.binary("passkey");
            table.binary("name");
            table.timestamp_tz("created_at").use_current();
            table.timestamp_tz("used_at").nullable();
            table
                .foreign(["vereniging_id", "user_id"])
                .references("users", ["vereniging_id", "id"]);
            table.index(["vereniging_id", "user_id"]);
            table.check("passkeys_credential_check", db::raw!("length(credential) = 32"));
            table.check(
                "passkeys_passkey_check",
                db::raw!("length(passkey) >= 29 AND get_byte(passkey, 0) = 1"),
            );
            table.check(
                "passkeys_name_check",
                db::raw!("length(name) >= 29 AND get_byte(name, 0) = 1"),
            );
        })
        .await?;
    tx.query(
        "ALTER TABLE passkeys ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
         CREATE POLICY vereniging ON passkeys USING (vereniging_id = current_vereniging());",
    )
    .unprepared()
    .await?;

    Ok(())
}
