// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security.
const RULES: &str = "
ALTER TABLE year_end_checks ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
ALTER TABLE jaarstukken_extensions ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON year_end_checks USING (vereniging_id = current_vereniging());
CREATE POLICY vereniging ON jaarstukken_extensions USING (vereniging_id = current_vereniging());
";

// The points of the year-end checklist a person ticked (docs/ARCHITECTURE.md 4.12), and the
// extensions of the term of the jaarstukken the ALV decided (BW 2:48 lid 1). An untick deletes the
// row; the audit log keeps both.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("year_end_checks", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("boekjaar_id");
            table.text("item");
            table.foreign_id("ticked_by");
            table.timestamp_tz("ticked_at").use_current();
            table.unique(["vereniging_id", "boekjaar_id", "item"]);
            table.check(
                "year_end_checks_item_check",
                db::raw!(
                    "item IN ('kasopname', 'voorraadtelling', 'debiteuren', 'overlopende_posten', 'afschrijvingen', 'resultaatbestemming')"
                ),
            );
            table
                .foreign(["vereniging_id", "boekjaar_id"])
                .references("boekjaren", ["vereniging_id", "id"])
                .cascade_on_delete();
            table
                .foreign(["vereniging_id", "ticked_by"])
                .references("users", ["vereniging_id", "id"]);
        })
        .await?;
    tx.schema()
        .create("jaarstukken_extensions", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("boekjaar_id");
            table.date("until");
            table.date("alv_on");
            table.foreign_id("recorded_by");
            table.timestamp_tz("recorded_at").use_current();
            table
                .foreign(["vereniging_id", "boekjaar_id"])
                .references("boekjaren", ["vereniging_id", "id"])
                .cascade_on_delete();
            table
                .foreign(["vereniging_id", "recorded_by"])
                .references("users", ["vereniging_id", "id"]);
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
