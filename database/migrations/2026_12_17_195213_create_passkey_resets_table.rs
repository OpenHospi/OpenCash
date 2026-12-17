// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// A reset of another user's passkeys (ASVS 5.0 6.5.6, 6.4.6; decision on #443). The penningmeester
// resets at once; a penningmeester's own reset is proposed by one bestuurslid and confirmed by a
// second, so a user has one open proposal at most. The builder has no partial index or policy.
const RULES: &str = "
CREATE UNIQUE INDEX passkey_resets_open ON passkey_resets (vereniging_id, user_id) WHERE confirmed_at IS NULL;
ALTER TABLE passkey_resets ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON passkey_resets USING (vereniging_id = current_vereniging());
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("passkey_resets", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("user_id");
            table.foreign_id("proposed_by");
            table.timestamp_tz("proposed_at").use_current();
            table.foreign_id("confirmed_by").nullable();
            table.timestamp_tz("confirmed_at").nullable();
            table
                .foreign(["vereniging_id", "user_id"])
                .references("users", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "proposed_by"])
                .references("users", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "confirmed_by"])
                .references("users", ["vereniging_id", "id"]);
            table.check(
                "passkey_resets_confirmed_check",
                db::raw!("(confirmed_by IS NULL) = (confirmed_at IS NULL)"),
            );
            table.check(
                "passkey_resets_other_check",
                db::raw!("user_id <> proposed_by AND user_id IS DISTINCT FROM confirmed_by"),
            );
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
