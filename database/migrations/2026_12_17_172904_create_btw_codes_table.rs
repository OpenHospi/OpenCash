// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: GSP OB aangifte & Suppletie 2025_3 and the forms of 2026 and 2027 (src/rules/btw_rubrieken.rs):
// a journal line carries the rubriek of the aangifte it counts in, 1a to 4b for the omzet and the
// btw owed on it and 5b for the voorbelasting; 5a is a sum, so no line carries it. The codes are
// shared and read-only for the application, as the RGS codes are; tests/it/btw_rubrieken.rs checks
// them against every generated form.
const RULES: &str = "
INSERT INTO btw_codes (code, rubriek) VALUES
    ('1a', '1a'), ('1b', '1b'), ('1c', '1c'), ('1d', '1d'), ('1e', '1e'), ('2a', '2a'),
    ('3a', '3a'), ('3b', '3b'), ('3c', '3c'), ('4a', '4a'), ('4b', '4b'), ('5b', '5b');
ALTER TABLE btw_codes ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY read ON btw_codes FOR SELECT USING (true);
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("btw_codes", |table| {
            table.text("code").primary();
            table.text("rubriek");
            table.check("btw_codes_rubriek_check", db::raw!("rubriek ~ '^[1-5][a-e]$'"));
        })
        .await?;
    tx.query(RULES).unprepared().await?;
    tx.schema()
        .alter("journal_lines", |table| {
            table.foreign(["btw_code"]).references("btw_codes", ["code"]);
        })
        .await
}
