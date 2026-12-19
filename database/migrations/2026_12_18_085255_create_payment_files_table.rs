// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// A declaratie is in one payment file until the penningmeester releases it, and a release is
// final; the rows are never deleted, so the record of each file stays.
const RULES: &str = "
CREATE UNIQUE INDEX payment_file_declaraties_once ON payment_file_declaraties (vereniging_id, declaratie_id)
    WHERE released_at IS NULL;

CREATE FUNCTION payment_files_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF TG_OP = 'DELETE' OR TG_TABLE_NAME = 'payment_files'
        OR OLD.released_at IS NOT NULL
        OR (NEW.id, NEW.vereniging_id, NEW.payment_file_id, NEW.declaratie_id)
            IS DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.payment_file_id, OLD.declaratie_id) THEN
        RAISE EXCEPTION 'a payment file is kept, and a release is final'
            USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = 'payment_files_kept';
    END IF;

    RETURN NEW;
END $$;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON payment_files
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION payment_files_kept();
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON payment_file_declaraties
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION payment_files_kept();

ALTER TABLE payment_files ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON payment_files USING (vereniging_id = current_vereniging());
ALTER TABLE payment_file_declaraties ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON payment_file_declaraties USING (vereniging_id = current_vereniging());
";

// NOTE: docs/ARCHITECTURE.md 4.5 "Uitbetalen": the SEPA payment file (pain.001) the penningmeester
// makes of approved declaraties, from one bank account of the vereniging. The file itself is not
// kept: it is written again from its declaraties on each download.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("payment_files", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("bank_account_id");
            table.foreign_id("made_by");
            table.timestamp_tz("made_at").use_current();
            // The day the bank executes the transfers.
            table.date("execution_on");
            table.unique(["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "bank_account_id"])
                .references("bank_accounts", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "made_by"])
                .references("users", ["vereniging_id", "id"]);
        })
        .await?;
    tx.schema()
        .create("payment_file_declaraties", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("payment_file_id");
            table.foreign_id("declaratie_id");
            table.foreign_id("released_by").nullable();
            table.timestamp_tz("released_at").nullable();
            table
                .unique(["vereniging_id", "payment_file_id", "declaratie_id"])
                .name("payment_file_declaraties_line_unique");
            table.index(["vereniging_id", "declaratie_id"]);
            table
                .foreign(["vereniging_id", "payment_file_id"])
                .references("payment_files", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "declaratie_id"])
                .references("declaraties", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "released_by"])
                .references("users", ["vereniging_id", "id"]);
            table.check(
                "payment_file_declaraties_released_check",
                db::raw!("(released_by IS NULL) = (released_at IS NULL)"),
            );
        })
        .await?;
    // The schema builder has no partial index, trigger or row-level security.
    tx.query(RULES).unprepared().await.map(drop)
}
