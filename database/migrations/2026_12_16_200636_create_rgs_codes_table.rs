// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::db::{self, Transaction};

// NOTE: no specification governs this: our own design. The RGS codes are shared and read-only
// for the application (a policy for reading only); the unique triple with `bookable` lets an
// account's foreign key refuse a code that is no bookable level.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rgs_codes", |table| {
            table.text("version");
            table.text("code");
            table.text("parent").nullable();
            table.small_integer("level");
            table.char("debit_credit").length(1).nullable();
            table.text("omslagcode").nullable();
            table.boolean("bookable");
            table.primary(["version", "code"]);
            table.unique(["version", "code", "bookable"]);
            table
                .foreign(["version", "parent"])
                .references("rgs_codes", ["version", "code"]);
            table
                .foreign(["version", "omslagcode"])
                .references("rgs_codes", ["version", "code"]);
            table.check("rgs_codes_level_check", db::raw!("level BETWEEN 1 AND 5"));
            table.check(
                "rgs_codes_debit_credit_check",
                db::raw!("debit_credit IN ('D', 'C')"),
            );
        })
        .await?;
    let codes = include_str!("../rgs/rgs-3.9.csv");
    db::query!(
        "INSERT INTO rgs_codes
         SELECT '3.9', f[1], nullif(f[2], ''), f[3]::smallint, nullif(f[4], ''), nullif(f[5], ''), f[6]::boolean
         FROM regexp_split_to_table({codes}::text, E'\\n') AS line, string_to_array(line, ',') AS f
         WHERE line <> '' AND line NOT LIKE '#%'"
    )
    .insert()
    .await?;
    tx.query(
        "ALTER TABLE rgs_codes ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
         CREATE POLICY read ON rgs_codes FOR SELECT USING (true);",
    )
    .unprepared()
    .await?;

    Ok(())
}
