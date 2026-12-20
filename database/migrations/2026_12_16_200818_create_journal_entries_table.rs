// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: BW 2:10 lid 1 and AWR art. 52 lid 1: the administratie shows the rights and obligations
// at all times, so a posted entry and its lines never change; a correction is a new entry.
// A line amount is signed cents, debit positive; an entry names its line count, so no line
// joins it later.
const RULES: &str = "
-- Locking the boekjaar queues the posts of one boekjaar, so each takes the next number, and
-- holds off its closing until they commit.
CREATE FUNCTION journal_entry_number() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
DECLARE
    boekjaar boekjaren;
BEGIN
    SELECT * INTO boekjaar FROM boekjaren
     WHERE vereniging_id = NEW.vereniging_id AND NEW.booked_on BETWEEN starts_on AND ends_on
       FOR NO KEY UPDATE;
    IF boekjaar.state IS DISTINCT FROM 'open' THEN
        RAISE EXCEPTION 'no open boekjaar holds %', NEW.booked_on
            USING ERRCODE = 'check_violation', CONSTRAINT = 'open_boekjaar';
    END IF;
    IF NEW.opening AND (boekjaar.follows IS NOT NULL OR NEW.booked_on <> boekjaar.starts_on) THEN
        RAISE EXCEPTION 'the opening entry opens the first boekjaar on its first day, not %', NEW.booked_on
            USING ERRCODE = 'check_violation', CONSTRAINT = 'opening_entry';
    END IF;
    NEW.boekjaar_id := boekjaar.id;
    NEW.number := 1 + coalesce((SELECT max(number) FROM journal_entries WHERE boekjaar_id = boekjaar.id), 0);

    RETURN NEW;
END $$;
CREATE TRIGGER number BEFORE INSERT ON journal_entries
    FOR EACH ROW EXECUTE FUNCTION journal_entry_number();

CREATE FUNCTION journal_line_kostenplaats() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF NEW.kostenplaats_id IS NULL AND EXISTS (SELECT FROM accounts
        WHERE vereniging_id = NEW.vereniging_id AND id = NEW.account_id AND rgs_code LIKE 'W%') THEN
        NEW.kostenplaats_id := (SELECT id FROM kostenplaatsen WHERE vereniging_id = NEW.vereniging_id AND standard);
        IF NEW.kostenplaats_id IS NULL THEN
            RAISE EXCEPTION 'a line on a result account needs a kostenplaats'
                USING ERRCODE = 'check_violation', CONSTRAINT = 'result_kostenplaats';
        END IF;
    END IF;

    RETURN NEW;
END $$;
CREATE TRIGGER kostenplaats BEFORE INSERT ON journal_lines
    FOR EACH ROW EXECUTE FUNCTION journal_line_kostenplaats();

-- NOTE: RGS 3.9 (referentiegrootboekschema.nl): the level-5 code Beg under a balans code is
-- 'Beginbalans (overname eindsaldo vorig jaar)', so each line of the opening entry carries it
-- where RGS has one, and a reserve's verloop (BW 2:378 lid 1) starts from its own beginsaldo.
-- The corrected lines of the opening entry carry it too; its reversal copies the original's lines.
CREATE FUNCTION journal_line_opening() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
DECLARE
    account accounts;
    opening boolean;
    corrects_opening boolean;
BEGIN
    SELECT e.opening, coalesce(o.opening, false) INTO opening, corrects_opening
      FROM journal_entries e
      LEFT JOIN journal_entries o ON o.vereniging_id = e.vereniging_id AND o.id = e.corrects
     WHERE e.vereniging_id = NEW.vereniging_id AND e.id = NEW.journal_entry_id;
    IF NOT opening AND NOT corrects_opening THEN
        RETURN NEW;
    END IF;
    SELECT * INTO account FROM accounts WHERE vereniging_id = NEW.vereniging_id AND id = NEW.account_id;
    IF account.rgs_code NOT LIKE 'B%' THEN
        IF opening THEN
            RAISE EXCEPTION 'the opening entry takes balans accounts only, not %', account.number
                USING ERRCODE = 'check_violation', CONSTRAINT = 'opening_balans';
        END IF;
        RETURN NEW;
    END IF;
    NEW.rgs_version := NULL;
    NEW.rgs_mutatie := (SELECT code FROM rgs_codes
                         WHERE version = account.rgs_version AND code = account.rgs_code || 'Beg'
                           AND parent = account.rgs_code AND level = 5);

    RETURN NEW;
END $$;
CREATE TRIGGER opening BEFORE INSERT ON journal_lines
    FOR EACH ROW EXECUTE FUNCTION journal_line_opening();

-- NOTE: RGS 3.9 (referentiegrootboekschema.nl): a level-5 mutatie code under a
-- balans code names the kind of movement, which the verloop of BW 2:368 lid 1 and 2:378 lid 1 needs.
-- A reversal keeps the RGS version of the line it reverses, even after the account moved on; any
-- other line's code hangs under the code its account has in the line's boekjaar.
CREATE FUNCTION journal_line_rgs_mutatie() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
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
CREATE TRIGGER rgs_mutatie BEFORE INSERT ON journal_lines
    FOR EACH ROW WHEN (NEW.rgs_mutatie IS NOT NULL) EXECUTE FUNCTION journal_line_rgs_mutatie();

-- NOTE: PostgreSQL 18 documentation, CREATE TRIGGER: a deferred constraint trigger fires at
-- commit, after the scope reset the vereniging, so the check reads as the row's own vereniging.
CREATE FUNCTION journal_entry_balanced() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
DECLARE
    entry bigint;
    scope text := current_setting('opencash.vereniging_id', true);
    expected integer;
    counted bigint;
    total numeric;
BEGIN
    IF TG_TABLE_NAME = 'journal_entries' THEN
        entry := NEW.id;
    ELSE
        entry := NEW.journal_entry_id;
    END IF;
    PERFORM set_config('opencash.vereniging_id', NEW.vereniging_id::text, true);
    SELECT e.line_count, count(l.id), coalesce(sum(l.amount), 0) INTO expected, counted, total
      FROM journal_entries e
      LEFT JOIN journal_lines l ON l.vereniging_id = e.vereniging_id AND l.journal_entry_id = e.id
     WHERE e.vereniging_id = NEW.vereniging_id AND e.id = entry
     GROUP BY e.line_count;
    PERFORM set_config('opencash.vereniging_id', coalesce(scope, ''), true);
    IF counted IS DISTINCT FROM expected OR total <> 0 THEN
        RAISE EXCEPTION 'journal entry % does not balance over its % lines', entry, expected
            USING ERRCODE = 'check_violation', CONSTRAINT = 'balanced';
    END IF;

    RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER balanced AFTER INSERT ON journal_entries DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION journal_entry_balanced();
CREATE CONSTRAINT TRIGGER balanced AFTER INSERT ON journal_lines DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION journal_entry_balanced();

-- The beginbalans of a boekjaar is its opening entry with the reversal and the corrected entry of a
-- correction of it, so the grootboek opens each account with the corrected beginsaldo (#346).
CREATE FUNCTION opens(entry journal_entries) RETURNS boolean
    LANGUAGE sql STABLE PARALLEL SAFE
BEGIN ATOMIC
    SELECT entry.opening OR EXISTS (
        SELECT FROM journal_entries o
         WHERE o.vereniging_id = entry.vereniging_id AND o.id IN (entry.reverses, entry.corrects) AND o.opening);
END;

CREATE FUNCTION journal_posted() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    RAISE EXCEPTION '% are posted and never change; post a correction', TG_TABLE_NAME
        USING ERRCODE = 'integrity_constraint_violation';
END $$;
CREATE TRIGGER posted BEFORE DELETE OR TRUNCATE ON journal_entries
    FOR EACH STATEMENT WHEN (NOT retention_erasing()) EXECUTE FUNCTION journal_posted();

-- A replacement of the data key re-encrypts the description and reason of a posted entry under
-- the new key, as the rekey user only (database/roles.sql); a redaction of the same transaction
-- (`redacted`, with the redactions table) seals them. Every other column stays as posted.
CREATE FUNCTION journal_entry_reencrypted() RETURNS trigger LANGUAGE plpgsql
    SET search_path = public, pg_temp AS $$
DECLARE
    kept journal_entries := NEW;
BEGIN
    kept.description := OLD.description;
    kept.reason := OLD.reason;
    IF kept IS DISTINCT FROM OLD OR (NEW.reason IS NULL) <> (OLD.reason IS NULL) THEN
        NULL;
    ELSIF current_user = 'opencash_rekey' THEN
        RETURN NEW;
    ELSIF (NEW.description = OLD.description
            OR redacted(OLD.vereniging_id, OLD.id, NULL, 'description') AND sealed_redaction(NEW.description))
        AND (NEW.reason IS NOT DISTINCT FROM OLD.reason
            OR redacted(OLD.vereniging_id, OLD.id, NULL, 'reason') AND sealed_redaction(NEW.reason)) THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION '% are posted and never change; post a correction', TG_TABLE_NAME
        USING ERRCODE = 'integrity_constraint_violation';
END $$;
CREATE TRIGGER posted_kept BEFORE UPDATE ON journal_entries
    FOR EACH ROW EXECUTE FUNCTION journal_entry_reencrypted();
CREATE TRIGGER posted BEFORE UPDATE OR DELETE OR TRUNCATE ON journal_lines
    FOR EACH STATEMENT WHEN (NOT retention_erasing()) EXECUTE FUNCTION journal_posted();

-- A boekjaar holds at most one opening entry.
CREATE UNIQUE INDEX journal_entries_opening ON journal_entries (boekjaar_id) WHERE opening;

ALTER TABLE journal_entries ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
ALTER TABLE journal_lines ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON journal_entries USING (vereniging_id = current_vereniging());
CREATE POLICY vereniging ON journal_lines USING (vereniging_id = current_vereniging());
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("journal_entries", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("boekjaar_id");
            table.big_integer("number");
            table.date("booked_on");
            table.binary("description");
            table.foreign_id("posted_by");
            table.timestamp_tz("posted_at").use_current();
            table.foreign_id("reverses").nullable();
            // A correction is the reversal and the corrected entry, posted together with one
            // reason; the corrected entry names the original it corrects. Any entry may keep the
            // reason a warning was overridden.
            table.foreign_id("corrects").nullable();
            table.binary("reason").nullable();
            table.integer("line_count");
            // The beginbalans of the vereniging's first boekjaar in OpenCash.
            table.boolean("opening").default(false);
            // The rule that posted the entry without a click; `posted_by` turned the rule on.
            table.text("automatic").nullable();
            // The MCP grant that posted it; its foreign key is added with mcp_grants.
            table.big_integer("mcp_grant_id").nullable();
            table.unique(["vereniging_id", "id"]);
            table.unique(["boekjaar_id", "number"]);
            table.unique(["vereniging_id", "corrects"]);
            table
                .foreign(["vereniging_id", "boekjaar_id"])
                .references("boekjaren", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "posted_by"])
                .references("users", ["vereniging_id", "id"]);
            table.check("journal_entries_number_check", db::raw!("number > 0"));
            table.check(
                "journal_entries_description_check",
                db::raw!("length(description) > 29 AND get_byte(description, 0) = 1"),
            );
            table.check("journal_entries_line_count_check", db::raw!("line_count >= 2"));
            table.check(
                "journal_entries_automatic_check",
                db::raw!("automatic IN ('mollie_day', 'mollie_settlement', 'mollie_invoice')"),
            );
            table.check(
                "journal_entries_opening_check",
                db::raw!("NOT opening OR (reverses IS NULL AND corrects IS NULL)"),
            );
            table.check(
                "journal_entries_reason_check",
                db::raw!("(reason IS NULL OR (length(reason) > 29 AND get_byte(reason, 0) = 1)) AND (corrects IS NULL OR reason IS NOT NULL)"),
            );
        })
        .await?;
    // A foreign key inside `create` comes before the unique key it refers to.
    tx.schema()
        .alter("journal_entries", |table| {
            table
                .foreign(["vereniging_id", "reverses"])
                .references("journal_entries", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "corrects"])
                .references("journal_entries", ["vereniging_id", "id"]);
        })
        .await?;
    tx.schema()
        .create("journal_lines", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("journal_entry_id");
            table.foreign_id("account_id");
            table.foreign_id("kostenplaats_id").nullable();
            table.foreign_id("subkostenplaats_id").nullable();
            table.big_integer("amount");
            table.text("btw_code").nullable();
            // The RGS mutatie code of a line on a balans account, in the RGS version of the account.
            table.text("rgs_version").nullable();
            table.text("rgs_mutatie").nullable();
            table
                .foreign(["rgs_version", "rgs_mutatie"])
                .references("rgs_codes", ["version", "code"]);
            table
                .foreign(["vereniging_id", "journal_entry_id"])
                .references("journal_entries", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "account_id"])
                .references("accounts", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "kostenplaats_id"])
                .references("kostenplaatsen", ["vereniging_id", "id"]);
            // The subkostenplaats belongs to the line's own kostenplaats.
            table
                .foreign(["vereniging_id", "kostenplaats_id", "subkostenplaats_id"])
                .references("subkostenplaatsen", ["vereniging_id", "kostenplaats_id", "id"]);
            table.foreign(["btw_code"]).references("btw_codes", ["code"]);
            // An asset refers to the line it came from.
            table.unique(["vereniging_id", "id"]);
            table.index(["vereniging_id", "journal_entry_id"]);
            table.check(
                "journal_lines_amount_check",
                db::raw!("amount <> 0 AND amount > -9223372036854775808"),
            );
            table.check("journal_lines_btw_code_check", db::raw!("btw_code <> ''"));
            table.check(
                "journal_lines_rgs_mutatie_check",
                db::raw!("(rgs_version IS NULL) = (rgs_mutatie IS NULL)"),
            );
            table.check(
                "journal_lines_subkostenplaats_check",
                db::raw!("subkostenplaats_id IS NULL OR kostenplaats_id IS NOT NULL"),
            );
        })
        .await?;
    // The schema builder has no trigger or row-level security.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
