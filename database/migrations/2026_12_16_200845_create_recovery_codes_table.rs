// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// A recovery code is kept as its SHA-256 and used once. The policy `sign_in` shows a guest's
// recovery the codes of the accounts whose sign-in index the transaction names, as `users` does,
// so a known and an unknown address take the same query (ASVS 5.0 6.3.8).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("recovery_codes", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("user_id");
            table.binary("hash").unique();
            table.timestamp_tz("used_at").nullable();
            table
                .foreign(["vereniging_id", "user_id"])
                .references("users", ["vereniging_id", "id"]);
            table.index(["vereniging_id", "user_id"]);
            table.check("recovery_codes_hash_check", db::raw!("length(hash) = 32"));
        })
        .await?;
    tx.query(
        "ALTER TABLE recovery_codes ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
         CREATE POLICY vereniging ON recovery_codes USING (vereniging_id = current_vereniging());
         CREATE POLICY sign_in ON recovery_codes FOR SELECT USING ((vereniging_id, user_id) IN (
             SELECT vereniging_id, id FROM users
              WHERE sign_in_index = decode(current_setting('opencash.sign_in_index', true), 'base64')));",
    )
    .unprepared()
    .await?;

    Ok(())
}
