// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// A proposal ends confirmed, withdrawn by its proposer or expired, and only an open one blocks a new
// proposal for the same user. The builder has no partial index.
// NOTE: decision on #443 (2026-12-18): a proposal to reset a penningmeester's passkeys expires after
// 7 days, and its proposer may withdraw it before a second bestuurslid confirms it.
const OPEN: &str = "
DROP INDEX passkey_resets_open;
CREATE UNIQUE INDEX passkey_resets_open ON passkey_resets (vereniging_id, user_id)
    WHERE confirmed_at IS NULL AND withdrawn_at IS NULL AND expired_at IS NULL;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("passkey_resets", |table| {
            table.timestamp_tz("withdrawn_at").nullable();
            table.timestamp_tz("expired_at").nullable();
            table.check(
                "passkey_resets_ended_check",
                db::raw!("num_nonnulls(confirmed_at, withdrawn_at, expired_at) <= 1"),
            );
        })
        .await?;
    tx.query(OPEN).unprepared().await?;

    Ok(())
}
