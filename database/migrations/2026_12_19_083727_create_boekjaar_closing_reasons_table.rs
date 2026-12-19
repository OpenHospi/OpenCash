// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security.
const RULES: &str = "
ALTER TABLE boekjaar_closing_reasons ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON boekjaar_closing_reasons USING (vereniging_id = current_vereniging());
";

// Why the penningmeester closed a boekjaar despite a warning: the Mollie-saldo account did not
// agree with Mollie's balance at its end (#832), with the difference in cents or none when Mollie
// could not be reached, or year-end points were not ticked (#926), with their number. The reason
// is encrypted as record `boekjaar_closing_reasons/<id>/reason`. The rows go with their boekjaar
// when its retention ends.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("boekjaar_closing_reasons", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("boekjaar_id");
            table.foreign_id("closed_by");
            table.timestamp_tz("closed_at").use_current();
            table.big_integer("mollie_difference").nullable();
            table.small_integer("open_points").default(0);
            table.binary("reason");
            table.check(
                "boekjaar_closing_reasons_difference_check",
                db::raw!("mollie_difference IS NULL OR mollie_difference <> 0"),
            );
            table.check(
                "boekjaar_closing_reasons_open_points_check",
                db::raw!("open_points >= 0"),
            );
            table.check(
                "boekjaar_closing_reasons_reason_check",
                db::raw!("length(reason) > 29 AND get_byte(reason, 0) = 1"),
            );
            table
                .foreign(["vereniging_id", "boekjaar_id"])
                .references("boekjaren", ["vereniging_id", "id"])
                .cascade_on_delete();
            table
                .foreign(["vereniging_id", "closed_by"])
                .references("users", ["vereniging_id", "id"]);
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
