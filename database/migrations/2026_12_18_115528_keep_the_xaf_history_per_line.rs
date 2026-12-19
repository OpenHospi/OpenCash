// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The tables of the first XAF import kept saldi per account only; a switch in the middle of a
// boekjaar needs every line. They take no row before this release, so they are replaced, and the
// migration stops if one holds a row anyway rather than lose it.
const REPLACE: &str = "
DO $$
BEGIN
    IF EXISTS (SELECT FROM xaf_imports) THEN
        RAISE EXCEPTION 'xaf_imports holds rows; move them to xaf_switches before this migration';
    END IF;
END $$;
DROP TABLE xaf_import_accounts;
DROP TABLE xaf_imports;
DROP FUNCTION xaf_import_kept();
DROP FUNCTION xaf_import_account_kept();
";

// Once its opening entry is posted, a switch is the history of the vereniging before OpenCash:
// nothing changes it but a new data key on its encrypted fields, and the deletion of the
// vereniging turns these triggers off. Before that, the penningmeester maps and may drop it.
// Inside the boekjaar of a confirmed switch, nothing is booked before the switch date but the
// opening entry, because the lines before it are the history.
const RULES: &str = "
ALTER TABLE xaf_switches ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON xaf_switches USING (vereniging_id = current_vereniging());
ALTER TABLE xaf_files ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON xaf_files USING (vereniging_id = current_vereniging());
ALTER TABLE xaf_accounts ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON xaf_accounts USING (vereniging_id = current_vereniging());
ALTER TABLE xaf_codes ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON xaf_codes USING (vereniging_id = current_vereniging());
ALTER TABLE xaf_lines ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON xaf_lines USING (vereniging_id = current_vereniging());

CREATE FUNCTION xaf_switch_confirmed(vereniging bigint, switch bigint) RETURNS boolean LANGUAGE sql STABLE
    RETURN EXISTS (SELECT FROM xaf_switches
                    WHERE vereniging_id = vereniging AND id = switch AND journal_entry_id IS NOT NULL);

CREATE FUNCTION xaf_switch_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF OLD.journal_entry_id IS NOT NULL THEN
        RAISE EXCEPTION 'xaf switch % is kept', OLD.id USING ERRCODE = 'integrity_constraint_violation',
            CONSTRAINT = 'xaf_switches_kept';
    END IF;

    RETURN coalesce(NEW, OLD);
END $$;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON xaf_switches
    FOR EACH ROW EXECUTE FUNCTION xaf_switch_kept();

-- The encrypted columns of each table, which a new data key rewrites as the rekey user.
CREATE FUNCTION xaf_part_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
DECLARE
    switch bigint := CASE TG_TABLE_NAME
        WHEN 'xaf_lines' THEN (SELECT xaf_switch_id FROM xaf_files
                                WHERE vereniging_id = OLD.vereniging_id AND id = (to_jsonb(OLD) ->> 'xaf_file_id')::bigint)
        ELSE (to_jsonb(OLD) ->> 'xaf_switch_id')::bigint END;
    encrypted text[] := CASE TG_TABLE_NAME
        WHEN 'xaf_files' THEN ARRAY['file'] WHEN 'xaf_accounts' THEN ARRAY['name']
        WHEN 'xaf_codes' THEN ARRAY['code', 'description'] ELSE ARRAY['description'] END;
BEGIN
    IF xaf_switch_confirmed(OLD.vereniging_id, switch)
        AND (TG_OP = 'DELETE' OR to_jsonb(OLD) - encrypted <> to_jsonb(NEW) - encrypted
             OR current_user <> 'opencash_rekey' AND to_jsonb(OLD) <> to_jsonb(NEW)) THEN
        RAISE EXCEPTION '% % of a confirmed xaf switch is kept', TG_TABLE_NAME, OLD.id
            USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = TG_TABLE_NAME || '_kept';
    END IF;

    RETURN coalesce(NEW, OLD);
END $$;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON xaf_files FOR EACH ROW EXECUTE FUNCTION xaf_part_kept();
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON xaf_accounts FOR EACH ROW EXECUTE FUNCTION xaf_part_kept();
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON xaf_codes FOR EACH ROW EXECUTE FUNCTION xaf_part_kept();
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON xaf_lines FOR EACH ROW EXECUTE FUNCTION xaf_part_kept();
-- The rekey user rewrites the encrypted columns of a confirmed switch, and reads what the trigger
-- above needs to find the switch.
GRANT SELECT (id, vereniging_id, journal_entry_id) ON xaf_switches TO opencash_rekey;
GRANT SELECT (id, vereniging_id, xaf_switch_id, file), UPDATE (file) ON xaf_files TO opencash_rekey;
GRANT SELECT (id, vereniging_id, xaf_switch_id, name), UPDATE (name) ON xaf_accounts TO opencash_rekey;
GRANT SELECT (id, vereniging_id, xaf_switch_id, code, description), UPDATE (code, description)
    ON xaf_codes TO opencash_rekey;
GRANT SELECT (id, vereniging_id, xaf_file_id, description), UPDATE (description) ON xaf_lines TO opencash_rekey;

-- A confirmed switch takes no new part either.
CREATE FUNCTION xaf_part_added() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
DECLARE
    switch bigint := CASE TG_TABLE_NAME
        WHEN 'xaf_lines' THEN (SELECT xaf_switch_id FROM xaf_files
                                WHERE vereniging_id = NEW.vereniging_id AND id = (to_jsonb(NEW) ->> 'xaf_file_id')::bigint)
        ELSE (to_jsonb(NEW) ->> 'xaf_switch_id')::bigint END;
BEGIN
    IF xaf_switch_confirmed(NEW.vereniging_id, switch) THEN
        RAISE EXCEPTION 'a confirmed xaf switch takes no new %', TG_TABLE_NAME
            USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = TG_TABLE_NAME || '_kept';
    END IF;

    RETURN NEW;
END $$;
CREATE TRIGGER added BEFORE INSERT ON xaf_files FOR EACH ROW EXECUTE FUNCTION xaf_part_added();
CREATE TRIGGER added BEFORE INSERT ON xaf_accounts FOR EACH ROW EXECUTE FUNCTION xaf_part_added();
CREATE TRIGGER added BEFORE INSERT ON xaf_codes FOR EACH ROW EXECUTE FUNCTION xaf_part_added();
CREATE TRIGGER added BEFORE INSERT ON xaf_lines FOR EACH ROW EXECUTE FUNCTION xaf_part_added();

CREATE FUNCTION xaf_switch_before() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF NOT NEW.opening AND EXISTS (
        SELECT FROM xaf_switches
         WHERE vereniging_id = NEW.vereniging_id AND boekjaar_id = NEW.boekjaar_id
           AND journal_entry_id IS NOT NULL AND NEW.booked_on < switched_on) THEN
        RAISE EXCEPTION 'the entries before % come from the xaf of the package before', NEW.booked_on
            USING ERRCODE = 'check_violation', CONSTRAINT = 'journal_entries_xaf_switch';
    END IF;

    RETURN NEW;
END $$;
CREATE TRIGGER xaf_switch BEFORE INSERT ON journal_entries
    FOR EACH ROW EXECUTE FUNCTION xaf_switch_before();

-- Every report reads the posted lines and the history of a confirmed switch together: the lines of
-- the current file up to the switch date, each transaction of it one entry. `corrected` marks an
-- entry that reverses another or that another reverses.
CREATE VIEW ledger_lines WITH (security_invoker = true) AS
SELECT l.vereniging_id, l.id, l.journal_entry_id, NULL::bigint AS xaf_line_id, 'j' || e.id AS entry_key,
       e.boekjaar_id, e.booked_on, e.number, NULL::text AS transaction, e.opening, opens(e) AS opens,
       e.reverses IS NOT NULL OR EXISTS (SELECT FROM journal_entries c
                                          WHERE c.vereniging_id = e.vereniging_id AND c.reverses = e.id) AS corrected,
       l.account_id, l.kostenplaats_id, l.subkostenplaats_id, l.amount, l.btw_code, l.rgs_mutatie
  FROM journal_lines l
  JOIN journal_entries e ON e.vereniging_id = l.vereniging_id AND e.id = l.journal_entry_id
UNION ALL
SELECT x.vereniging_id, x.id, NULL, x.id, 'x' || f.id || '/' || x.journal || '/' || x.transaction,
       s.boekjaar_id, x.booked_on, NULL, x.transaction, false, false, false, x.account_id, x.kostenplaats_id, x.subkostenplaats_id, x.amount, x.btw_code, NULL
  FROM xaf_lines x
  JOIN xaf_files f ON f.vereniging_id = x.vereniging_id AND f.id = x.xaf_file_id AND f.kind = 'lopend'
  JOIN xaf_switches s ON s.vereniging_id = f.vereniging_id AND s.id = f.xaf_switch_id
 WHERE s.journal_entry_id IS NOT NULL AND NOT x.opening;
";

// NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-18 on #107 and #599): a vereniging switches on
// any date with the XAF of the current boekjaar up to that date, and optionally of the last one it
// closed elsewhere. Each file stays as it came, encrypted as record `xaf_files/<id>/file`; each
// transaction line becomes a history line that the reports read beside the posted lines.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(REPLACE).unprepared().await?;
    tx.schema()
        .create("xaf_switches", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            // The first boekjaar in OpenCash.
            table.foreign_id("boekjaar_id");
            // The first day OpenCash books; the first day of the boekjaar without a current file.
            table.date("switched_on");
            // The account number length the switch gives the vereniging.
            table.small_integer("number_length");
            table.foreign_id("uploaded_by");
            table.timestamp_tz("uploaded_at").use_current();
            // The opening entry the confirmed switch posted; none while the penningmeester maps.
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
            table.check(
                "xaf_switches_number_length_check",
                db::raw!("number_length BETWEEN 4 AND 6"),
            );
        })
        .await?;
    tx.schema()
        .create("xaf_files", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("xaf_switch_id");
            // `afgesloten`, the last boekjaar closed elsewhere, or `lopend`, the current one.
            table.text("kind");
            // Encrypted under the vereniging's key, as record `xaf_files/<id>/file`.
            table.binary("file");
            table.text("fiscal_year");
            table.date("starts_on");
            table.date("ends_on");
            // The RGSVersion of the file, when it names one.
            table.text("rgs_version").nullable();
            table.unique(["vereniging_id", "xaf_switch_id", "kind"]);
            table.unique(["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "xaf_switch_id"])
                .references("xaf_switches", ["vereniging_id", "id"])
                .cascade_on_delete();
            table.check("xaf_files_kind_check", db::raw!("kind IN ('afgesloten', 'lopend')"));
            table.check("xaf_files_dates_check", db::raw!("starts_on <= ends_on"));
        })
        .await?;
    tx.schema()
        .create("xaf_accounts", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("xaf_switch_id");
            // The accID of the files, and the number it has at the vereniging's account number length.
            table.text("acc_id");
            table.text("number");
            // Encrypted under the vereniging's key, as record `xaf_accounts/<id>/name`.
            table.binary("name");
            table.boolean("balans");
            // The RGScode of the file, as it came.
            table.text("rgs_code").nullable();
            table.foreign_id("account_id").nullable();
            // The kostenplaats of a result line that names none.
            table.foreign_id("kostenplaats_id").nullable();
            table.unique(["vereniging_id", "xaf_switch_id", "acc_id"]);
            table.unique(["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "xaf_switch_id"])
                .references("xaf_switches", ["vereniging_id", "id"])
                .cascade_on_delete();
            table
                .foreign(["vereniging_id", "account_id"])
                .references("accounts", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "kostenplaats_id"])
                .references("kostenplaatsen", ["vereniging_id", "id"]);
            table.check("xaf_accounts_number_check", db::raw!("number ~ '^[0-9]{{4,6}}$'"));
            table.check(
                "xaf_accounts_kostenplaats_check",
                db::raw!("kostenplaats_id IS NULL OR NOT balans"),
            );
        })
        .await?;
    tx.schema()
        .create("xaf_codes", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("xaf_switch_id");
            // `cost` and `project` of the lines, or a `vat` code of the general ledger.
            table.text("kind");
            // Encrypted under the vereniging's key, as records `xaf_codes/<id>/code` and
            // `xaf_codes/<id>/description`; only a btw code has a description.
            table.binary("code");
            table.binary("description").nullable();
            table.foreign_id("kostenplaats_id").nullable();
            table.foreign_id("subkostenplaats_id").nullable();
            table.text("btw_code").nullable();
            table.unique(["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "xaf_switch_id"])
                .references("xaf_switches", ["vereniging_id", "id"])
                .cascade_on_delete();
            table
                .foreign(["vereniging_id", "kostenplaats_id"])
                .references("kostenplaatsen", ["vereniging_id", "id"]);
            // A project carries the kostenplaats of its subkostenplaats.
            table
                .foreign(["vereniging_id", "kostenplaats_id", "subkostenplaats_id"])
                .references("subkostenplaatsen", ["vereniging_id", "kostenplaats_id", "id"]);
            table.foreign(["btw_code"]).references("btw_codes", ["code"]);
            table.check("xaf_codes_kind_check", db::raw!("kind IN ('cost', 'project', 'vat')"));
            table.check(
                "xaf_codes_target_check",
                db::raw!(
                    "(kind <> 'vat' OR kostenplaats_id IS NULL) AND (kind = 'project' OR subkostenplaats_id IS NULL)
                     AND (kind <> 'project' OR (kostenplaats_id IS NULL) = (subkostenplaats_id IS NULL))
                     AND (kind = 'vat' OR btw_code IS NULL) AND (kind = 'vat') = (description IS NOT NULL)"
                ),
            );
        })
        .await?;
    tx.schema()
        .create("xaf_lines", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("xaf_file_id");
            // The jrnID and the transaction nr of the file.
            table.text("journal");
            table.text("transaction");
            table.date("booked_on");
            // A line of the opening balance of the closed year, which is no transaction.
            table.boolean("opening").default(false);
            table.foreign_id("xaf_account_id");
            table.foreign_id("cost_id").nullable();
            table.foreign_id("project_id").nullable();
            table.foreign_id("vat_id").nullable();
            // Cents, debit positive.
            table.big_integer("amount");
            // Encrypted under the vereniging's key, as record `xaf_lines/<id>/description`.
            table.binary("description");
            // What the confirmation maps the line to, as a journal line carries it.
            table.foreign_id("account_id").nullable();
            table.foreign_id("kostenplaats_id").nullable();
            table.foreign_id("subkostenplaats_id").nullable();
            table.text("btw_code").nullable();
            table.index(["vereniging_id", "xaf_file_id"]);
            table
                .foreign(["vereniging_id", "xaf_file_id"])
                .references("xaf_files", ["vereniging_id", "id"])
                .cascade_on_delete();
            table
                .foreign(["vereniging_id", "xaf_account_id"])
                .references("xaf_accounts", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "cost_id"])
                .references("xaf_codes", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "project_id"])
                .references("xaf_codes", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "vat_id"])
                .references("xaf_codes", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "account_id"])
                .references("accounts", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "kostenplaats_id"])
                .references("kostenplaatsen", ["vereniging_id", "id"]);
            // The subkostenplaats belongs to the line's own kostenplaats, as on a journal line.
            table
                .foreign(["vereniging_id", "kostenplaats_id", "subkostenplaats_id"])
                .references("subkostenplaatsen", ["vereniging_id", "kostenplaats_id", "id"]);
            table.foreign(["btw_code"]).references("btw_codes", ["code"]);
            table.check(
                "xaf_lines_subkostenplaats_check",
                db::raw!("subkostenplaats_id IS NULL OR kostenplaats_id IS NOT NULL"),
            );
        })
        .await?;
    // The schema builder has no trigger, view or row-level security.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
