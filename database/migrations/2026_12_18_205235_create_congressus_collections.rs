// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security.
const RULES: &str = "
ALTER TABLE congressus_collections ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON congressus_collections USING (vereniging_id = current_vereniging());
";

// What a bank line collected of each Congressus sale invoice: a direct debit positive, a storno
// negative, so the sum is what the bank received of the invoice (#698).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("congressus_collections", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("congressus_invoice_id");
            table.foreign_id("bank_line_id");
            table.big_integer("cents");
            table.unique(["vereniging_id", "bank_line_id", "congressus_invoice_id"]);
            table.index(["vereniging_id", "congressus_invoice_id"]);
            table
                .foreign(["vereniging_id", "congressus_invoice_id"])
                .references("congressus_invoices", ["vereniging_id", "id"])
                .cascade_on_delete();
            table
                .foreign(["vereniging_id", "bank_line_id"])
                .references("bank_lines", ["vereniging_id", "id"])
                .cascade_on_delete();
            table.check("congressus_collections_cents_check", db::raw!("cents <> 0"));
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
