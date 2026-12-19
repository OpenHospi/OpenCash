// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: BW 2:10 lid 3 and AWR art. 52 lid 4: the uploaded statement file is a source record of the
// administratie, kept as it came for the archive and the full export (docs/ARCHITECTURE.md 4.10 and
// 4.11), so a user never changes or deletes its row; only the retention schedule and the exit flow
// remove one.
const RULES: &str = "
CREATE FUNCTION bank_files_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    RAISE EXCEPTION 'a bank statement file is kept' USING ERRCODE = 'integrity_constraint_violation',
        CONSTRAINT = 'bank_files_kept';
END $$;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON bank_files
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION bank_files_kept();
CREATE TRIGGER kept_whole BEFORE TRUNCATE ON bank_files
    FOR EACH STATEMENT EXECUTE FUNCTION bank_files_kept();

ALTER TABLE bank_files ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON bank_files USING (vereniging_id = current_vereniging());
";

// An accepted statement upload. Its bytes sit in the file storage, encrypted under the vereniging's
// key as record `bank_files/<id>/original`; the row says who uploaded it, when, and which days its
// statements cover.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("bank_files", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("uploaded_by");
            table.timestamp_tz("uploaded_at").use_current();
            // The first opening and the last closing date of the file's statements.
            table.date("starts_on");
            table.date("ends_on");
            table.unique(["vereniging_id", "id"]);
            table.index(["vereniging_id", "ends_on"]);
            table
                .foreign(["vereniging_id", "uploaded_by"])
                .references("users", ["vereniging_id", "id"]);
            table.check("bank_files_dates_check", db::raw!("starts_on <= ends_on"));
        })
        .await?;
    // The schema builder has no trigger or row-level security.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
