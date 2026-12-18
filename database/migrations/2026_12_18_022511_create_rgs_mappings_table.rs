// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

const RULES: &str = "
ALTER TABLE rgs_mappings ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY read ON rgs_mappings FOR SELECT USING (true);

-- Loads a later RGS release: its codes, as generate-codes.py writes them, and the mapping from
-- the release before, as generate-mapping.py writes it. A loaded release never changes, so only
-- the tables' owner, in a migration, lifts the lock, and only for this one load.
CREATE FUNCTION load_rgs_release(previous text, release text, codes text, mapping text) RETURNS void
    LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    ALTER TABLE rgs_codes NO FORCE ROW LEVEL SECURITY;
    ALTER TABLE rgs_mappings NO FORCE ROW LEVEL SECURITY;
    INSERT INTO rgs_codes
    SELECT release, f[1], nullif(f[2], ''), f[3]::smallint, nullif(f[4], ''), nullif(f[5], ''), f[6]::boolean
      FROM regexp_split_to_table(codes, E'\\n') AS line, string_to_array(line, ',') AS f
     WHERE line <> '' AND line NOT LIKE '#%';
    INSERT INTO rgs_mappings
    SELECT previous, f[1], release, f[2]
      FROM regexp_split_to_table(mapping, E'\\n') AS line, string_to_array(line, ',') AS f
     WHERE line <> '' AND line NOT LIKE '#%';
    ALTER TABLE rgs_codes FORCE ROW LEVEL SECURITY;
    ALTER TABLE rgs_mappings FORCE ROW LEVEL SECURITY;
END $$;
REVOKE EXECUTE ON FUNCTION load_rgs_release FROM PUBLIC;

-- A vereniging's accounts share one RGS version, so a new account or boekjaar takes theirs; a
-- vereniging without accounts starts on the version of the default chart of accounts.
CREATE FUNCTION current_rgs_version() RETURNS text LANGUAGE sql STABLE
    RETURN coalesce((SELECT rgs_version FROM accounts WHERE vereniging_id = current_vereniging() LIMIT 1), '3.9');
ALTER TABLE accounts ALTER COLUMN rgs_version SET DEFAULT current_rgs_version();
ALTER TABLE boekjaren ALTER COLUMN rgs_version SET DEFAULT current_rgs_version();

-- Only the state moves, and a vastgesteld boekjaar never changes again; an open boekjaar moves to
-- another RGS version with its accounts.
CREATE OR REPLACE FUNCTION boekjaar_final() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF TG_OP = 'DELETE' OR OLD.state = 'vastgesteld'
        OR to_jsonb(OLD) - 'state' - 'vastgesteld_on' - 'rgs_version'
            <> to_jsonb(NEW) - 'state' - 'vastgesteld_on' - 'rgs_version'
        OR (OLD.rgs_version <> NEW.rgs_version AND (OLD.state <> 'open' OR NEW.state <> 'open')) THEN
        RAISE EXCEPTION 'boekjaar % cannot change', OLD.id USING ERRCODE = 'integrity_constraint_violation';
    END IF;

    RETURN NEW;
END $$;

-- A closed boekjaar keeps the RGS code each account had when it closed; an open one follows the
-- account, so a new code applies to open boekjaren only. Reopening lets it follow again, on the
-- RGS version its accounts have moved to since.
CREATE OR REPLACE FUNCTION boekjaar_rgs_codes() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF OLD.state = 'open' THEN
        INSERT INTO boekjaar_accounts (vereniging_id, boekjaar_id, account_id, rgs_version, rgs_code)
        SELECT vereniging_id, NEW.id, id, rgs_version, rgs_code FROM accounts WHERE vereniging_id = NEW.vereniging_id;
    ELSIF NEW.state = 'open' THEN
        DELETE FROM boekjaar_accounts WHERE vereniging_id = NEW.vereniging_id AND boekjaar_id = NEW.id;
        UPDATE boekjaren b SET rgs_version = a.rgs_version
          FROM (SELECT rgs_version FROM accounts WHERE vereniging_id = NEW.vereniging_id LIMIT 1) a
         WHERE b.vereniging_id = NEW.vereniging_id AND b.id = NEW.id AND b.rgs_version <> a.rgs_version;
    END IF;

    RETURN NULL;
END $$;
";

// NOTE: RGS 3.9 workbook, sheets Recap and RGS3.9def-versus-RGS3.8: each release lists, per code,
// the code it had in every earlier release, and never deletes a code but marks it Inactief. One
// old code may map to several new ones (WAfsAivLks splits), so the key holds both sides. The old
// release's own codes are not loaded: OpenCash started on RGS 3.9.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rgs_mappings", |table| {
            table.text("from_version");
            table.text("from_code");
            table.text("to_version");
            table.text("to_code");
            table.primary(["from_version", "from_code", "to_version", "to_code"]);
            table
                .foreign(["to_version", "to_code"])
                .references("rgs_codes", ["version", "code"]);
        })
        .await?;
    tx.query(RULES).unprepared().await?;
    let mapping = include_str!("../rgs/mapping-3.8-3.9.csv");
    db::query!("SELECT load_rgs_release('3.8', '3.9', '', {mapping})")
        .statement()
        .await?;

    Ok(())
}
