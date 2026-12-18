// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

const RULES: &str = "
ALTER TABLE rgs_moves ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON rgs_moves USING (vereniging_id = current_vereniging());

-- A boekjaar keeps the RGS version it opened with, and only the state moves; a vastgesteld boekjaar
-- never changes again.
CREATE OR REPLACE FUNCTION boekjaar_final() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF TG_OP = 'DELETE' OR OLD.state = 'vastgesteld'
        OR to_jsonb(OLD) - 'state' - 'vastgesteld_on' <> to_jsonb(NEW) - 'state' - 'vastgesteld_on' THEN
        RAISE EXCEPTION 'boekjaar % cannot change', OLD.id USING ERRCODE = 'integrity_constraint_violation';
    END IF;

    RETURN NEW;
END $$;

-- A closed boekjaar keeps the RGS code each account had when it closed. An open boekjaar follows its
-- accounts while they are on its RGS version; once they moved to a later one, it keeps the codes
-- of its own version (Account::move_to_rgs), open or closed, reopened or not.
CREATE OR REPLACE FUNCTION boekjaar_rgs_codes() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF OLD.state = 'open' THEN
        INSERT INTO boekjaar_accounts (vereniging_id, boekjaar_id, account_id, rgs_version, rgs_code)
        SELECT vereniging_id, NEW.id, id, rgs_version, rgs_code FROM accounts
         WHERE vereniging_id = NEW.vereniging_id AND rgs_version = NEW.rgs_version
        ON CONFLICT DO NOTHING;
    ELSIF NEW.state = 'open' THEN
        DELETE FROM boekjaar_accounts k USING accounts a
         WHERE k.vereniging_id = NEW.vereniging_id AND k.boekjaar_id = NEW.id
           AND a.vereniging_id = k.vereniging_id AND a.id = k.account_id AND a.rgs_version = NEW.rgs_version;
    END IF;

    RETURN NULL;
END $$;

-- The mutatie code of a line hangs under the code its account has in the line's boekjaar.
CREATE OR REPLACE FUNCTION journal_line_rgs_mutatie() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
DECLARE
    account record;
    reversed text;
BEGIN
    SELECT o.rgs_version INTO reversed
      FROM journal_entries e
      JOIN journal_lines o ON o.vereniging_id = e.vereniging_id AND o.journal_entry_id = e.reverses
     WHERE e.vereniging_id = NEW.vereniging_id AND e.id = NEW.journal_entry_id
       AND o.account_id = NEW.account_id AND o.rgs_mutatie = NEW.rgs_mutatie
       AND o.rgs_version = coalesce(NEW.rgs_version, o.rgs_version)
     LIMIT 1;
    IF reversed IS NOT NULL THEN
        NEW.rgs_version := reversed;
        RETURN NEW;
    END IF;
    SELECT a.number, coalesce(k.rgs_version, a.rgs_version) AS rgs_version, coalesce(k.rgs_code, a.rgs_code) AS rgs_code
      INTO account
      FROM accounts a
      JOIN journal_entries e ON e.vereniging_id = a.vereniging_id AND e.id = NEW.journal_entry_id
      LEFT JOIN boekjaar_accounts k ON k.vereniging_id = a.vereniging_id AND k.boekjaar_id = e.boekjaar_id
                                   AND k.account_id = a.id
     WHERE a.vereniging_id = NEW.vereniging_id AND a.id = NEW.account_id;
    NEW.rgs_version := coalesce(NEW.rgs_version, account.rgs_version);
    IF account.rgs_code NOT LIKE 'B%' OR NEW.rgs_version IS DISTINCT FROM account.rgs_version
        OR NOT EXISTS (SELECT FROM rgs_codes
                        WHERE version = NEW.rgs_version AND code = NEW.rgs_mutatie AND parent = account.rgs_code AND level = 5) THEN
        RAISE EXCEPTION 'mutatie code % is no level-5 code under % (RGS %) of account %',
                NEW.rgs_mutatie, account.rgs_code, account.rgs_version, account.number
            USING ERRCODE = 'check_violation', CONSTRAINT = 'journal_lines_rgs_mutatie';
    END IF;

    RETURN NEW;
END $$;
";

// NOTE: docs/ARCHITECTURE.md 4.8 (owner, 2026-12-18 on #515): a new RGS release applies from the
// next boekjaar, so the penningmeester's confirmed codes wait here until that boekjaar opens, and
// an open boekjaar never mixes the codes of two releases.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rgs_moves", |table| {
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("account_id");
            table.text("to_version");
            table.text("to_code");
            table.boolean("to_bookable").default(true);
            table.primary(["vereniging_id", "account_id"]);
            table
                .foreign(["vereniging_id", "account_id"])
                .references("accounts", ["vereniging_id", "id"])
                .cascade_on_delete();
            table
                .foreign(["to_version", "to_code", "to_bookable"])
                .references("rgs_codes", ["version", "code", "bookable"]);
            table.check("rgs_moves_to_bookable_check", db::raw!("to_bookable"));
        })
        .await?;

    tx.query(RULES).unprepared().await.map(drop)
}
