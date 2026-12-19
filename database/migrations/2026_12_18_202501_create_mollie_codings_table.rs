// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security.
const RULES: &str = "
ALTER TABLE mollie_codings ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON mollie_codings USING (vereniging_id = current_vereniging());
";

// The coding of the daily Mollie proposal (#706): the coding each booked payment, refund or
// chargeback got, and the rules the penningmeester keeps with Onthouden per recognition key.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("mollie_codings", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            // The blind index of the recognition key, as on `mollie_transactions.recognition`.
            table.binary("recognition");
            table.foreign_id("account_id");
            table.foreign_id("kostenplaats_id").nullable();
            table.foreign_id("subkostenplaats_id").nullable();
            table.text("btw").nullable();
            table.foreign_id("created_by");
            table.timestamp_tz("created_at").use_current();
            table.unique(["vereniging_id", "recognition"]);
            table.check("mollie_codings_btw_check", db::raw!("btw IN ('hoog', 'laag')"));
            table.check(
                "mollie_codings_subkostenplaats_check",
                db::raw!("subkostenplaats_id IS NULL OR kostenplaats_id IS NOT NULL"),
            );
            table
                .foreign(["vereniging_id", "account_id"])
                .references("accounts", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "kostenplaats_id"])
                .references("kostenplaatsen", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "kostenplaats_id", "subkostenplaats_id"])
                .references("subkostenplaatsen", ["vereniging_id", "kostenplaats_id", "id"]);
            table
                .foreign(["vereniging_id", "created_by"])
                .references("users", ["vereniging_id", "id"]);
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
