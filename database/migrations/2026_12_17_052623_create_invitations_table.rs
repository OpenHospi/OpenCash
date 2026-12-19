// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// Each e-mail with an invitation link is a row; only the user's latest row opens enrolment, so
// sending again voids the earlier link. `sent_by` is empty for the OpenCash team at the console.
// The role the invitation offers becomes the user's when a passkey accepts it: the first one, or
// a fresh sign-in with the one the user has; `accepted_at` makes the link single use.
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
            table.text("kind").nullable();
            table.date("appointed_on").nullable();
            table.timestamp_tz("accepted_at").nullable();
            // The day the mail of an invitation from the Congressus member list goes out; a day
            // holds at most the vereniging's daily number, so the rest waits (ARCHITECTURE 4.4, #709).
            table.date("mailed_on").nullable();
            table
                .foreign(["vereniging_id", "user_id"])
                .references("users", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "sent_by"])
                .references("users", ["vereniging_id", "id"]);
            table.index(["vereniging_id", "user_id"]);
            table.index(["vereniging_id", "mailed_on"]);
            table.check(
                "invitations_kind_check",
                db::raw!("kind IN ('penningmeester', 'bestuur', 'kascommissie', 'aspirant_penningmeester')"),
            );
            // NOTE: BW 2:48 lid 2: the ALV appoints the kascommissie, so its invitation carries the date.
            table.check(
                "invitations_appointed_on_check",
                db::raw!("(appointed_on IS NOT NULL) = (kind IS NOT DISTINCT FROM 'kascommissie')"),
            );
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
