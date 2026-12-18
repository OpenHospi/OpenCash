// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// Once its opening entry is posted, an import is the history of the boekjaar before OpenCash, so
// nothing changes it but a new data key on the encrypted file and names; the deletion of the
// vereniging turns these triggers off.
const RULES: &str = "
ALTER TABLE xaf_imports ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON xaf_imports USING (vereniging_id = current_vereniging());
ALTER TABLE xaf_import_accounts ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON xaf_import_accounts USING (vereniging_id = current_vereniging());

CREATE FUNCTION xaf_import_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF OLD.journal_entry_id IS NOT NULL
        AND (TG_OP = 'DELETE' OR to_jsonb(OLD) - 'file' <> to_jsonb(NEW) - 'file') THEN
        RAISE EXCEPTION 'xaf import % is kept', OLD.id USING ERRCODE = 'integrity_constraint_violation',
            CONSTRAINT = 'xaf_imports_kept';
    END IF;

    RETURN coalesce(NEW, OLD);
END $$;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON xaf_imports
    FOR EACH ROW EXECUTE FUNCTION xaf_import_kept();

CREATE FUNCTION xaf_import_account_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF EXISTS (SELECT FROM xaf_imports
                WHERE vereniging_id = OLD.vereniging_id AND id = OLD.xaf_import_id AND journal_entry_id IS NOT NULL)
        AND (TG_OP = 'DELETE' OR to_jsonb(OLD) - 'name' <> to_jsonb(NEW) - 'name') THEN
        RAISE EXCEPTION 'xaf import account % is kept', OLD.id USING ERRCODE = 'integrity_constraint_violation',
            CONSTRAINT = 'xaf_import_accounts_kept';
    END IF;

    RETURN coalesce(NEW, OLD);
END $$;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON xaf_import_accounts
    FOR EACH ROW EXECUTE FUNCTION xaf_import_account_kept();
";

// NOTE: docs/ARCHITECTURE.md 4.8 and 4.12 (owner, 2026-12-18 on #107): a vereniging reads in the
// XAF of the last boekjaar it closed elsewhere. The file stays as it came, encrypted under the
// vereniging's key as record `xaf_imports/<id>/file`, and each of its accounts keeps its saldi and
// the OpenCash account and kostenplaats the penningmeester mapped it to, for the prior-year figures.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("xaf_imports", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            // The first boekjaar in OpenCash, which starts the day after the imported one ends.
            table.foreign_id("boekjaar_id");
            table.binary("file");
            table.text("fiscal_year");
            table.date("starts_on");
            table.date("ends_on");
            // The RGSVersion of the file, when it names one.
            table.text("rgs_version").nullable();
            // The account number length the import gives the vereniging.
            table.small_integer("number_length");
            table.foreign_id("uploaded_by");
            table.timestamp_tz("uploaded_at").use_current();
            // The opening entry the confirmed import posted; none while the penningmeester maps.
            table.foreign_id("journal_entry_id").nullable();
            table.unique(["vereniging_id"]);
            table.unique(["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "boekjaar_id"])
                .references("boekjaren", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "uploaded_by"])
                .references("users", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "journal_entry_id"])
                .references("journal_entries", ["vereniging_id", "id"]);
            table.check("xaf_imports_dates_check", db::raw!("starts_on <= ends_on"));
            table.check(
                "xaf_imports_number_length_check",
                db::raw!("number_length BETWEEN 4 AND 6"),
            );
        })
        .await?;
    tx.schema()
        .create("xaf_import_accounts", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("xaf_import_id");
            // The accID of the file, and the number it has at the vereniging's account number length.
            table.text("acc_id");
            table.text("number");
            // Encrypted under the vereniging's key, as record `xaf_import_accounts/<id>/name`.
            table.binary("name");
            table.boolean("balans");
            // The RGScode of the file, as it came.
            table.text("rgs_code").nullable();
            // Cents, debit positive: the saldo at the start and at the end of the imported boekjaar.
            table.big_integer("opening");
            table.big_integer("closing");
            table.foreign_id("account_id").nullable();
            table.foreign_id("kostenplaats_id").nullable();
            table.unique(["vereniging_id", "xaf_import_id", "acc_id"]);
            table
                .foreign(["vereniging_id", "xaf_import_id"])
                .references("xaf_imports", ["vereniging_id", "id"])
                .cascade_on_delete();
            table
                .foreign(["vereniging_id", "account_id"])
                .references("accounts", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "kostenplaats_id"])
                .references("kostenplaatsen", ["vereniging_id", "id"]);
            table.check("xaf_import_accounts_number_check", db::raw!("number ~ '^[0-9]{{4,6}}$'"));
            table.check(
                "xaf_import_accounts_kostenplaats_check",
                db::raw!("kostenplaats_id IS NULL OR NOT balans"),
            );
        })
        .await?;
    // The schema builder has no trigger or row-level security.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
