// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security.
const RULES: &str = "
ALTER TABLE kasopnames ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON kasopnames USING (vereniging_id = current_vereniging());
";

// A count of a kas (#1057): the amount counted, the saldo the books held that day, and the entry
// that booked the difference on Kasverschillen, which holds the reason; a count without a
// difference books nothing. The rows go with their boekjaar when its retention ends.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("kasopnames", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("boekjaar_id");
            table.foreign_id("account_id");
            table.date("counted_on");
            table.big_integer("counted");
            table.big_integer("books");
            table.foreign_id("journal_entry_id").nullable();
            table.foreign_id("counted_by");
            table.timestamp_tz("counted_at").use_current();
            table.check("kasopnames_counted_check", db::raw!("counted >= 0"));
            table.check(
                "kasopnames_entry_check",
                db::raw!("(counted = books) = (journal_entry_id IS NULL)"),
            );
            table
                .foreign(["vereniging_id", "boekjaar_id"])
                .references("boekjaren", ["vereniging_id", "id"])
                .cascade_on_delete();
            table
                .foreign(["vereniging_id", "account_id"])
                .references("accounts", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "journal_entry_id"])
                .references("journal_entries", ["vereniging_id", "id"])
                .cascade_on_delete();
            table
                .foreign(["vereniging_id", "counted_by"])
                .references("users", ["vereniging_id", "id"]);
            table.index(["vereniging_id", "boekjaar_id", "account_id"]);
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
