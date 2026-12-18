// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// NOTE: docs/ARCHITECTURE.md 4.4 (owner, 2026-12-18, #708): the sign-in screen looks an address up
// before it knows the vereniging. The policy `sign_in` shows a guest's sign-in the rows whose index
// the transaction names, as `sign_in_domains` does for a domain; the admin user has no privilege on
// `users`, so it reads no index.
const RULES: &str = "
CREATE INDEX users_sign_in_index ON users (sign_in_index);
CREATE POLICY sign_in ON users FOR SELECT
    USING (sign_in_index = decode(current_setting('opencash.sign_in_index', true), 'base64'));
";

/// The platform-wide blind index of every user's e-mail address, under OpenBao's `sign-in-lookup`
/// key; empty until `users:index-sign-in` fills the users that came before it.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.binary("sign_in_index").nullable();
        })
        .await?;
    // The schema builder has no row-level security.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
