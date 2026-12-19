// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security.
const RULES: &str = "
ALTER TABLE reserves ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
ALTER TABLE reserve_transfers ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
ALTER TABLE resultaatbestemmingen ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON reserves USING (vereniging_id = current_vereniging());
CREATE POLICY vereniging ON reserve_transfers USING (vereniging_id = current_vereniging());
CREATE POLICY vereniging ON resultaatbestemmingen USING (vereniging_id = current_vereniging());
";

// The reserves of the eigen vermogen (docs/ARCHITECTURE.md 4.8): per reserve account its purpose,
// encrypted as record `reserves/<id>/purpose`, the decision of the ALV or the bestuur, and the
// kostenplaats whose costs the resultaatbestemming proposes to withdraw. A release or a
// redesignation is an entry between two reserve accounts, its reason encrypted as record
// `reserve_transfers/<id>/reason`. The resultaatbestemming of a boekjaar is the entry it posted.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("reserves", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("account_id");
            table.binary("purpose");
            table.text("decided_by");
            table.date("decided_on");
            table.foreign_id("kostenplaats_id").nullable();
            table.unique(["vereniging_id", "account_id"]);
            table.check(
                "reserves_decided_by_check",
                db::raw!("decided_by IN ('alv', 'bestuur')"),
            );
            table.check(
                "reserves_purpose_check",
                db::raw!("length(purpose) > 29 AND get_byte(purpose, 0) = 1"),
            );
            table
                .foreign(["vereniging_id", "account_id"])
                .references("accounts", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "kostenplaats_id"])
                .references("kostenplaatsen", ["vereniging_id", "id"]);
        })
        .await?;
    tx.schema()
        .create("reserve_transfers", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("journal_entry_id");
            table.foreign_id("from_account");
            table.foreign_id("to_account");
            table.text("kind");
            table.text("decided_by");
            table.binary("reason");
            table.unique(["vereniging_id", "journal_entry_id"]);
            table.check(
                "reserve_transfers_kind_check",
                db::raw!("kind IN ('vrijval', 'herbestemming')"),
            );
            table.check(
                "reserve_transfers_decided_by_check",
                db::raw!("decided_by IN ('alv', 'bestuur')"),
            );
            table.check(
                "reserve_transfers_accounts_check",
                db::raw!("from_account <> to_account"),
            );
            table.check(
                "reserve_transfers_reason_check",
                db::raw!("length(reason) > 29 AND get_byte(reason, 0) = 1"),
            );
            table
                .foreign(["vereniging_id", "journal_entry_id"])
                .references("journal_entries", ["vereniging_id", "id"])
                .cascade_on_delete();
            table
                .foreign(["vereniging_id", "from_account"])
                .references("accounts", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "to_account"])
                .references("accounts", ["vereniging_id", "id"]);
        })
        .await?;
    tx.schema()
        .create("resultaatbestemmingen", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("boekjaar_id");
            table.foreign_id("journal_entry_id");
            table.unique(["vereniging_id", "journal_entry_id"]);
            table
                .foreign(["vereniging_id", "boekjaar_id"])
                .references("boekjaren", ["vereniging_id", "id"])
                .cascade_on_delete();
            table
                .foreign(["vereniging_id", "journal_entry_id"])
                .references("journal_entries", ["vereniging_id", "id"])
                .cascade_on_delete();
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
