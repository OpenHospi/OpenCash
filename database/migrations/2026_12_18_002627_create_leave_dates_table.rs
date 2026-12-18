// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// Each end date a bestuurslid set for a vereniging that leaves, with the bestuursleden of that
// moment, who hear when the deletion is done. The builder has no policy.
// NOTE: decision 10 on #759 (2026-12-18): one bestuurslid sets the end date; the confirmation of the
// deletion goes to the bestuur of the day it was set.
const RULES: &str = "
ALTER TABLE leave_dates ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON leave_dates USING (vereniging_id = current_vereniging());
ALTER TABLE leave_recipients ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON leave_recipients USING (vereniging_id = current_vereniging());
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("leave_dates", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.date("leaves_on");
            table.foreign_id("set_by");
            table.timestamp_tz("set_at").use_current();
            table.unique(["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "set_by"])
                .references("users", ["vereniging_id", "id"]);
        })
        .await?;
    tx.schema()
        .create("leave_recipients", |table| {
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("leave_date_id");
            table.foreign_id("user_id");
            table.primary(["leave_date_id", "user_id"]);
            table
                .foreign(["vereniging_id", "leave_date_id"])
                .references("leave_dates", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "user_id"])
                .references("users", ["vereniging_id", "id"]);
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
