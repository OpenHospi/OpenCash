// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::db::Transaction;

// An encrypted field is an algorithm byte (1: AES-256-GCM), a 12-byte nonce, the ciphertext and
// a 16-byte tag, so a plaintext written by mistake is refused.
const SQL: &str = "
CREATE TABLE data_keys (
    vereniging_id bigint PRIMARY KEY DEFAULT current_vereniging() REFERENCES verenigingen,
    wrapped text NOT NULL CHECK (wrapped LIKE 'vault:v%')
);
ALTER TABLE data_keys ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON data_keys USING (vereniging_id = current_vereniging());

DROP INDEX users_email_unique;
ALTER TABLE users
    DROP COLUMN name,
    DROP COLUMN email,
    ADD COLUMN name bytea NOT NULL CHECK (length(name) >= 29 AND get_byte(name, 0) = 1),
    ADD COLUMN email bytea NOT NULL CHECK (length(email) >= 29 AND get_byte(email, 0) = 1),
    ADD COLUMN email_index bytea NOT NULL CHECK (length(email_index) = 32),
    ADD UNIQUE (vereniging_id, email_index);
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(SQL).unprepared().await?;

    Ok(())
}
