// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// A concept is a booking form its author saved without posting: no number, no line in the
// ledger, and the whole form encrypted as one record, its description included.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("concepts", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("user_id");
            table.binary("form");
            table.timestamp_tz("saved_at").use_current();
            table
                .foreign(["vereniging_id", "user_id"])
                .references("users", ["vereniging_id", "id"]);
            table.index(["vereniging_id", "user_id"]);
            table.check(
                "concepts_form_check",
                db::raw!("length(form) > 29 AND get_byte(form, 0) = 1"),
            );
        })
        .await?;
    tx.query(
        "ALTER TABLE concepts ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
         CREATE POLICY vereniging ON concepts USING (vereniging_id = current_vereniging());",
    )
    .unprepared()
    .await?;

    Ok(())
}
