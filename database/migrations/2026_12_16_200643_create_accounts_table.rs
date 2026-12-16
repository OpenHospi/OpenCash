// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::db::{self, Transaction};

// An account number has the vereniging's length, checked at commit so the penningmeester can
// renumber every account and change the length in one transaction. A disabled account keeps its
// number. A kostenplaats may have its own kas or bank account, still the vereniging's.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE FUNCTION current_account_number_length() RETURNS smallint LANGUAGE sql STABLE
             RETURN (SELECT account_number_length FROM verenigingen WHERE id = current_vereniging())",
    )
    .unprepared()
    .await?;
    tx.schema()
        .create("accounts", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.text("number");
            table
                .small_integer("number_length")
                .default(db::raw!("current_account_number_length()"));
            table.text("name");
            table.text("name_en");
            table.text("rgs_version").default("3.9");
            table.text("rgs_code");
            table.boolean("rgs_bookable").default(true);
            table.text("show_when");
            table.boolean("enabled");
            table.foreign_id("kostenplaats_id").nullable();
            table.unique(["vereniging_id", "id"]);
            table.unique(["vereniging_id", "number"]);
            table
                .foreign(["vereniging_id", "number_length"])
                .references("verenigingen", ["id", "account_number_length"])
                .initially_deferred();
            table
                .foreign(["rgs_version", "rgs_code", "rgs_bookable"])
                .references("rgs_codes", ["version", "code", "bookable"]);
            table
                .foreign(["vereniging_id", "kostenplaats_id"])
                .references("kostenplaatsen", ["vereniging_id", "id"]);
            table.check(
                "accounts_number_check",
                db::raw!("number ~ '^[0-9]+$' AND length(number) = number_length"),
            );
            table.check("accounts_rgs_bookable_check", db::raw!("rgs_bookable"));
            table.check(
                "accounts_show_when_check",
                db::raw!("show_when IN ('altijd', 'btw-plichtig', 'vpb-plichtig', 'voorraad', 'boekverkoop')"),
            );
            table.check(
                "accounts_kostenplaats_check",
                db::raw!("kostenplaats_id IS NULL OR rgs_code LIKE 'BLimKas%' OR rgs_code LIKE 'BLimBan%'"),
            );
        })
        .await?;
    tx.query(
        "ALTER TABLE accounts ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
         CREATE POLICY vereniging ON accounts USING (vereniging_id = current_vereniging());",
    )
    .unprepared()
    .await?;

    Ok(())
}
