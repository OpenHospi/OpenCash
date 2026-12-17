// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// Each e-mail with an invitation link is a row; only the user's latest row opens enrolment, so
// sending again voids the earlier link. `sent_by` is empty for the OpenCash team at the console.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("invitations", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.big_integer("user_id");
            table.big_integer("sent_by").nullable();
            table
                .foreign(["vereniging_id", "user_id"])
                .references("users", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "sent_by"])
                .references("users", ["vereniging_id", "id"]);
            table.index(["vereniging_id", "user_id"]);
        })
        .await?;
    tx.query(
        "ALTER TABLE invitations ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
         CREATE POLICY vereniging ON invitations USING (vereniging_id = current_vereniging());",
    )
    .unprepared()
    .await?;

    Ok(())
}
