// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// An encrypted field is an algorithm byte (1: AES-256-GCM), a 12-byte nonce, the ciphertext and
// a 16-byte tag, so a plaintext written by mistake is refused. The e-mail address is found by its
// blind index.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("users", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.binary("name");
            table.binary("email");
            table.binary("email_index");
            table.timestamp_tz("sessions_ended_at").nullable();
            table.binary("locale").nullable();
            table.unique(["vereniging_id", "id"]);
            table.unique(["vereniging_id", "email_index"]);
            table.check(
                "users_name_check",
                db::raw!("length(name) >= 29 AND get_byte(name, 0) = 1"),
            );
            table.check(
                "users_email_check",
                db::raw!("length(email) >= 29 AND get_byte(email, 0) = 1"),
            );
            table.check("users_email_index_check", db::raw!("length(email_index) = 32"));
            table.check(
                "users_locale_check",
                db::raw!("locale IS NULL OR (length(locale) >= 29 AND get_byte(locale, 0) = 1)"),
            );
        })
        .await?;
    tx.query(
        "ALTER TABLE users ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
         CREATE POLICY vereniging ON users USING (vereniging_id = current_vereniging());",
    )
    .unprepared()
    .await?;

    Ok(())
}
