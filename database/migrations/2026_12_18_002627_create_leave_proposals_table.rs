// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The end date of a vereniging that leaves: one bestuurslid proposes it and a second confirms, so a
// vereniging has one open proposal at most. A confirmed proposal keeps the bestuursleden of that
// moment, who hear when the deletion is done. The builder has no partial index or policy.
// NOTE: decision on #104 (2026-12-18): two bestuursleden set the end date, as they appoint a
// penningmeester; the confirmation of the deletion goes to the bestuur of the day it was set.
const RULES: &str = "
CREATE UNIQUE INDEX leave_proposals_open ON leave_proposals (vereniging_id) WHERE confirmed_at IS NULL;
ALTER TABLE leave_proposals ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON leave_proposals USING (vereniging_id = current_vereniging());
ALTER TABLE leave_recipients ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON leave_recipients USING (vereniging_id = current_vereniging());
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("leave_proposals", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.date("leaves_on");
            table.foreign_id("proposed_by");
            table.timestamp_tz("proposed_at").use_current();
            table.foreign_id("confirmed_by").nullable();
            table.timestamp_tz("confirmed_at").nullable();
            table.unique(["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "proposed_by"])
                .references("users", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "confirmed_by"])
                .references("users", ["vereniging_id", "id"]);
            table.check(
                "leave_proposals_confirmed_check",
                db::raw!("(confirmed_by IS NULL) = (confirmed_at IS NULL)"),
            );
            table.check(
                "leave_proposals_second_check",
                db::raw!("confirmed_by IS DISTINCT FROM proposed_by"),
            );
        })
        .await?;
    tx.schema()
        .create("leave_recipients", |table| {
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("leave_proposal_id");
            table.foreign_id("user_id");
            table.primary(["leave_proposal_id", "user_id"]);
            table
                .foreign(["vereniging_id", "leave_proposal_id"])
                .references("leave_proposals", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "user_id"])
                .references("users", ["vereniging_id", "id"]);
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
