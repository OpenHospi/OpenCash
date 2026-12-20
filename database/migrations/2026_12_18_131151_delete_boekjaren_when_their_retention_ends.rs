// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The stichting's bestuur records a preservation order as a hold on the admin chain, metadata
// only. The deletion that runs by itself reads it through a definer function, and the admin page
// through its view (docs/ARCHITECTURE.md 4.11 and 4.14).
const HOLDS: &str = "
CREATE POLICY retention_holds ON admin_audit_records FOR SELECT TO opencash_owner
    USING (action IN ('hold_started', 'hold_lifted'));

CREATE FUNCTION vereniging_held(vereniging bigint) RETURNS boolean
    LANGUAGE sql STABLE SECURITY DEFINER SET search_path = public, pg_temp
    RETURN coalesce((SELECT action = 'hold_started' FROM admin_audit_records
                      WHERE vereniging_id = vereniging AND action IN ('hold_started', 'hold_lifted')
                      ORDER BY seq DESC LIMIT 1), false);
REVOKE EXECUTE ON FUNCTION vereniging_held(bigint) FROM PUBLIC;
";

// Every report sums the lines of the boekjaren before the one it shows. A deleted boekjaar keeps
// its row (its dates and the RGS codes it closed with) and its saldi per account, kostenplaats,
// subkostenplaats, btw code and mutatie, which `ledger_lines` gives beside the lines, so every
// report of a later boekjaar keeps its figures.
// NOTE: BW 2:10 lid 1: the balans of a boekjaar stays what it was when its predecessor is gone.
const LEDGER: &str = "
ALTER TABLE carried_saldi ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON carried_saldi USING (vereniging_id = current_vereniging());
REVOKE INSERT, UPDATE, DELETE ON carried_saldi FROM opencash;
CREATE FUNCTION carried_saldi_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    RAISE EXCEPTION 'carried saldi never change' USING ERRCODE = 'integrity_constraint_violation';
END $$;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE OR TRUNCATE ON carried_saldi
    FOR EACH STATEMENT EXECUTE FUNCTION carried_saldi_kept();

-- Every report reads the posted lines, the history of a confirmed switch (the lines of the current
-- file up to the switch date, each transaction of it one entry) and the carried saldi together.
-- `corrected` marks an entry that reverses another or that another reverses.
CREATE VIEW ledger_lines WITH (security_invoker = true) AS
SELECT l.vereniging_id, l.id, l.journal_entry_id, NULL::bigint AS xaf_line_id, 'j' || e.id AS entry_key,
       e.boekjaar_id, e.booked_on, e.number, NULL::text AS transaction, e.opening, opens(e) AS opens,
       e.reverses IS NOT NULL OR EXISTS (SELECT FROM journal_entries c
                                          WHERE c.vereniging_id = e.vereniging_id AND c.reverses = e.id) AS corrected,
       l.account_id, l.kostenplaats_id, l.subkostenplaats_id, l.amount, l.btw_code, l.rgs_mutatie, l.rgs_version,
       l.relatie_id
  FROM journal_lines l
  JOIN journal_entries e ON e.vereniging_id = l.vereniging_id AND e.id = l.journal_entry_id
UNION ALL
SELECT x.vereniging_id, x.id, NULL, x.id, 'x' || f.id || '/' || x.journal || '/' || x.transaction,
       s.boekjaar_id, x.booked_on, NULL, x.transaction, false, false, false, x.account_id, x.kostenplaats_id, x.subkostenplaats_id, x.amount, x.btw_code, NULL, NULL,
       x.relatie_id
  FROM xaf_lines x
  JOIN xaf_files f ON f.vereniging_id = x.vereniging_id AND f.id = x.xaf_file_id AND f.kind = 'lopend'
  JOIN xaf_switches s ON s.vereniging_id = f.vereniging_id AND s.id = f.xaf_switch_id
 WHERE s.journal_entry_id IS NOT NULL AND NOT x.opening
UNION ALL
SELECT c.vereniging_id, c.id, NULL, NULL, 'c' || c.id, c.boekjaar_id, y.ends_on, NULL, NULL, false, false, false,
       c.account_id, c.kostenplaats_id, c.subkostenplaats_id, c.amount, c.btw_code, c.rgs_mutatie, c.rgs_version,
       NULL::bigint
  FROM carried_saldi c
  JOIN boekjaren y ON y.vereniging_id = c.vereniging_id AND y.id = c.boekjaar_id;

-- An account holds a balance in an open boekjaar: a balans account carries its balance into the
-- next boekjaar, a result account starts each boekjaar at zero. A history line is no balance.
CREATE FUNCTION account_holds_balance(account accounts) RETURNS boolean
    LANGUAGE sql STABLE PARALLEL SAFE
BEGIN ATOMIC
    SELECT EXISTS (
        SELECT FROM boekjaren b
         WHERE b.vereniging_id = account.vereniging_id AND b.state = 'open'
           AND (SELECT coalesce(sum(l.amount), 0)
                  FROM ledger_lines l
                 WHERE l.vereniging_id = account.vereniging_id AND l.account_id = account.id
                   AND l.xaf_line_id IS NULL AND l.booked_on <= b.ends_on
                   AND (account.rgs_code LIKE 'B%' OR l.booked_on >= b.starts_on)) <> 0);
END;

-- An account whose status no longer asks for it stays while it holds a balance in an open
-- boekjaar, so the last aangifte can still be settled on it.
CREATE FUNCTION account_shown(account accounts, on_date date) RETURNS boolean
    LANGUAGE sql STABLE STRICT PARALLEL SAFE
    RETURN account_shown(account.show_when, on_date) OR account_holds_balance(account);

-- A deleted boekjaar takes no new entry. The trigger `number` sets the boekjaar, and triggers run
-- in the order of their names, so this one is named to run after it.
CREATE FUNCTION journal_entry_not_erased() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF EXISTS (SELECT FROM boekjaren WHERE vereniging_id = NEW.vereniging_id AND id = NEW.boekjaar_id
                                       AND erased_on IS NOT NULL) THEN
        RAISE EXCEPTION 'boekjaar % was deleted when its retention ended', NEW.boekjaar_id
            USING ERRCODE = 'check_violation', CONSTRAINT = 'journal_entries_erased';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER retained BEFORE INSERT ON journal_entries
    FOR EACH ROW EXECUTE FUNCTION journal_entry_not_erased();

ALTER TABLE retention_notices ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON retention_notices USING (vereniging_id = current_vereniging());
REVOKE UPDATE, DELETE ON retention_notices FROM opencash;
ALTER TABLE retention_deletions ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON retention_deletions USING (vereniging_id = current_vereniging());
REVOKE UPDATE ON retention_deletions FROM opencash;
ALTER TABLE kept_entries ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON kept_entries USING (vereniging_id = current_vereniging());
CREATE POLICY retention ON kept_entries FOR SELECT TO opencash_owner
    USING (current_setting('opencash.retention_due', true) = 'on');
REVOKE INSERT, UPDATE, DELETE ON kept_entries FROM opencash;
";

// Deletes the oldest boekjaar of the current vereniging once its retention ended: kept 7 years
// after its end, then 1 year for the export only. Its row stays with its dates, the RGS codes it
// closed with and its carried saldi. A boekjaar that something kept still refers to (a later
// correction, an unpaid declaratie) waits; so does every boekjaar under a hold. Open items stay:
// an unlinked document, a declaratie not yet decided or paid, a bank line still to process. An
// entry in `keep` stays, with its document that is still current, until `erase_kept_entries`.
// `today` is the app's date in the Netherlands, as its clock is injected for the tests.
// NOTE: BW 2:10 lid 3, AWR art. 52 lid 4 and docs/ARCHITECTURE.md 4.11 (owner, 2026-12-15).
const ERASE: &str = "
-- Deletes `entries` with what hangs on them: their paid declaraties and the payment files left
-- empty, their documents and those in `bonnen`, their bank lines, the assets bought in them with
-- every depreciation of those assets, the bank statements and files up to `upto` that hold no
-- line any more, and each relatie without a user that no line names any more. Only the owner's own functions call it, with the flag of `retention_erasing()`
-- set; a row something kept still refers to stops it with a foreign key violation.
CREATE FUNCTION erase_entries(v bigint, entries bigint[], bonnen bigint[], upto date)
    RETURNS TABLE (document_ids bigint[], bank_file_ids bigint[])
    LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
DECLARE
    paid bigint[];
    gone_assets bigint[];
    named bigint[];
BEGIN
    paid := ARRAY(SELECT d.id FROM declaraties d
                   WHERE d.vereniging_id = v AND d.status = 'uitbetaald'
                     AND d.journal_entry_id = ANY (entries) AND d.paid_entry_id = ANY (entries));
    DELETE FROM payment_file_declaraties p WHERE p.vereniging_id = v AND p.declaratie_id = ANY (paid);
    DELETE FROM payment_files f
     WHERE f.vereniging_id = v
       AND NOT EXISTS (SELECT FROM payment_file_declaraties p WHERE p.vereniging_id = v AND p.payment_file_id = f.id);
    WITH gone AS (DELETE FROM declaraties d WHERE d.vereniging_id = v AND d.id = ANY (paid) RETURNING d.document_id)
    SELECT bonnen || ARRAY(SELECT document_id FROM gone WHERE document_id IS NOT NULL) INTO bonnen;
    WITH gone AS (
        DELETE FROM documents d
         WHERE d.vereniging_id = v
           AND (d.journal_entry_id = ANY (entries) OR (d.journal_entry_id IS NULL AND d.id = ANY (bonnen)))
        RETURNING d.id)
    SELECT array_agg(id) INTO document_ids FROM gone;
    DELETE FROM bank_lines l WHERE l.vereniging_id = v AND l.journal_entry_id = ANY (entries);
    DELETE FROM bank_foreign_lines l WHERE l.vereniging_id = v AND l.journal_entry_id = ANY (entries);
    DELETE FROM bank_statements s
     WHERE s.vereniging_id = v AND s.closing_on <= upto
       AND NOT EXISTS (SELECT FROM bank_lines l WHERE l.vereniging_id = v AND l.bank_statement_id = s.id);
    WITH gone AS (
        DELETE FROM bank_files f
         WHERE f.vereniging_id = v AND f.ends_on <= upto
           AND NOT EXISTS (SELECT FROM bank_lines l
                            WHERE l.vereniging_id = v AND l.booked_on BETWEEN f.starts_on AND f.ends_on)
        RETURNING f.id)
    SELECT array_agg(id) INTO bank_file_ids FROM gone;
    gone_assets := ARRAY(SELECT s.id FROM assets s
                           JOIN journal_lines l ON l.vereniging_id = s.vereniging_id AND l.id = s.journal_line_id
                          WHERE s.vereniging_id = v AND l.journal_entry_id = ANY (entries));
    DELETE FROM asset_depreciations d WHERE d.vereniging_id = v AND d.asset_id = ANY (gone_assets);
    DELETE FROM assets s WHERE s.vereniging_id = v AND s.id = ANY (gone_assets);
    named := ARRAY(SELECT DISTINCT l.relatie_id FROM journal_lines l
                    WHERE l.vereniging_id = v AND l.journal_entry_id = ANY (entries) AND l.relatie_id IS NOT NULL);
    DELETE FROM journal_lines l WHERE l.vereniging_id = v AND l.journal_entry_id = ANY (entries);
    DELETE FROM journal_entries e WHERE e.vereniging_id = v AND e.id = ANY (entries);
    -- A relatie keeps its name only while a line needs it (AVG art. 5 lid 1 onder e); a member's
    -- stays with the member's account.
    DELETE FROM relaties r
     WHERE r.vereniging_id = v AND r.id = ANY (named) AND r.user_id IS NULL
       AND NOT EXISTS (SELECT FROM journal_lines l WHERE l.vereniging_id = v AND l.relatie_id = r.id)
       AND NOT EXISTS (SELECT FROM xaf_lines x WHERE x.vereniging_id = v AND x.relatie_id = r.id);

    RETURN NEXT;
END $$;
REVOKE EXECUTE ON FUNCTION erase_entries(bigint, bigint[], bigint[], date) FROM PUBLIC;

CREATE FUNCTION erase_boekjaar(boekjaar bigint, today date, keep bigint[])
    RETURNS TABLE (outcome text, document_ids bigint[], bank_file_ids bigint[])
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    v bigint := current_vereniging();
    y boekjaren;
    kept bigint[];
    entries bigint[];
    bonnen bigint[];
    carried bigint[];
BEGIN
    IF today IS NULL OR NOT isfinite(today) THEN
        RAISE EXCEPTION 'the day % is no finite date', today USING ERRCODE = 'invalid_parameter_value';
    END IF;
    SELECT * INTO y FROM boekjaren b WHERE b.vereniging_id = v AND b.id = boekjaar FOR UPDATE;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'vereniging % has no boekjaar %', v, boekjaar USING ERRCODE = 'no_data_found';
    END IF;
    IF y.erased_on IS NOT NULL THEN
        RETURN QUERY SELECT 'erased_before', NULL::bigint[], NULL::bigint[];
        RETURN;
    ELSIF today <= (y.ends_on + interval '8 years')::date THEN
        RETURN QUERY SELECT 'not_due', NULL::bigint[], NULL::bigint[];
        RETURN;
    ELSIF EXISTS (SELECT FROM boekjaren b WHERE b.vereniging_id = v AND b.ends_on < y.starts_on
                                            AND b.erased_on IS NULL) THEN
        RETURN QUERY SELECT 'not_oldest', NULL::bigint[], NULL::bigint[];
        RETURN;
    ELSIF vereniging_held(v) THEN
        RETURN QUERY SELECT 'held', NULL::bigint[], NULL::bigint[];
        RETURN;
    END IF;

    kept := ARRAY(SELECT e.id FROM journal_entries e
                   WHERE e.vereniging_id = v AND e.boekjaar_id = y.id AND e.id = ANY (coalesce(keep, '{}')));
    entries := ARRAY(SELECT e.id FROM journal_entries e
                      WHERE e.vereniging_id = v AND e.boekjaar_id = y.id AND e.id <> ALL (kept));
    PERFORM set_config('opencash.retention_erase', 'on', true);
    BEGIN
        INSERT INTO carried_saldi (vereniging_id, boekjaar_id, account_id, kostenplaats_id, subkostenplaats_id,
                                   btw_code, rgs_mutatie, rgs_version, amount)
            SELECT v, y.id, l.account_id, l.kostenplaats_id, l.subkostenplaats_id, l.btw_code, l.rgs_mutatie,
                   l.rgs_version, sum(l.amount)
              FROM ledger_lines l
             WHERE l.vereniging_id = v AND l.boekjaar_id = y.id
               AND (l.journal_entry_id IS NULL OR l.journal_entry_id <> ALL (kept))
             GROUP BY l.account_id, l.kostenplaats_id, l.subkostenplaats_id, l.btw_code, l.rgs_mutatie, l.rgs_version
            HAVING sum(l.amount) <> 0;
        INSERT INTO kept_entries (vereniging_id, journal_entry_id, boekjaar_id, kept_on)
            SELECT v, k, y.id, today FROM unnest(kept) AS k;
        -- A refused declaratie of the boekjaar goes with it, and a payment file with its last one.
        DELETE FROM payment_file_declaraties p
         WHERE p.vereniging_id = v
           AND p.declaratie_id IN (
               SELECT d.id FROM declaraties d
                WHERE d.vereniging_id = v AND d.status = 'afgewezen'
                  AND (d.decided_at AT TIME ZONE 'Europe/Amsterdam')::date <= y.ends_on);
        WITH gone AS (
            DELETE FROM declaraties d
             WHERE d.vereniging_id = v AND d.status = 'afgewezen'
               AND (d.decided_at AT TIME ZONE 'Europe/Amsterdam')::date <= y.ends_on
            RETURNING d.document_id)
        SELECT array_agg(document_id) INTO bonnen FROM gone WHERE document_id IS NOT NULL;
        WITH gone AS (
            DELETE FROM xaf_lines x
             WHERE x.vereniging_id = v
               AND x.xaf_file_id IN (SELECT f.id FROM xaf_files f JOIN xaf_switches s ON s.vereniging_id = f.vereniging_id
                                                                                    AND s.id = f.xaf_switch_id
                                      WHERE f.vereniging_id = v AND s.boekjaar_id = y.id)
            RETURNING x.relatie_id)
        SELECT array_agg(DISTINCT relatie_id) INTO carried FROM gone WHERE relatie_id IS NOT NULL;
        DELETE FROM xaf_codes c
         WHERE c.vereniging_id = v
           AND c.xaf_switch_id IN (SELECT s.id FROM xaf_switches s WHERE s.vereniging_id = v AND s.boekjaar_id = y.id);
        DELETE FROM xaf_accounts a
         WHERE a.vereniging_id = v
           AND a.xaf_switch_id IN (SELECT s.id FROM xaf_switches s WHERE s.vereniging_id = v AND s.boekjaar_id = y.id);
        DELETE FROM xaf_files f
         WHERE f.vereniging_id = v
           AND f.xaf_switch_id IN (SELECT s.id FROM xaf_switches s WHERE s.vereniging_id = v AND s.boekjaar_id = y.id);
        DELETE FROM xaf_switches s WHERE s.vereniging_id = v AND s.boekjaar_id = y.id;
        DELETE FROM begroting_regels r
         WHERE r.vereniging_id = v
           AND r.begroting_id IN (SELECT g.id FROM begrotingen g WHERE g.vereniging_id = v AND g.boekjaar_id = y.id);
        DELETE FROM begroting_reserves r
         WHERE r.vereniging_id = v
           AND r.begroting_id IN (SELECT g.id FROM begrotingen g WHERE g.vereniging_id = v AND g.boekjaar_id = y.id);
        DELETE FROM begrotingen g WHERE g.vereniging_id = v AND g.boekjaar_id = y.id;
        DELETE FROM boekjaar_reopenings r WHERE r.vereniging_id = v AND r.boekjaar_id = y.id;
        SELECT e.document_ids, e.bank_file_ids INTO document_ids, bank_file_ids
          FROM erase_entries(v, entries, coalesce(bonnen, '{}'), y.ends_on) e;
        -- A relatie carried over from the XAF goes with its last line, as erase_entries does.
        DELETE FROM relaties r
         WHERE r.vereniging_id = v AND r.id = ANY (coalesce(carried, '{}')) AND r.user_id IS NULL
           AND NOT EXISTS (SELECT FROM journal_lines l WHERE l.vereniging_id = v AND l.relatie_id = r.id)
           AND NOT EXISTS (SELECT FROM xaf_lines x WHERE x.vereniging_id = v AND x.relatie_id = r.id);
        DELETE FROM betalingen_aan_personen p WHERE p.vereniging_id = v AND p.paid_on <= y.ends_on;
        DELETE FROM ontvanger_jaren j WHERE j.vereniging_id = v AND make_date(j.year, 12, 31) <= y.ends_on;
        DELETE FROM vrijwilligersregeling_jaren j WHERE j.vereniging_id = v AND make_date(j.year, 12, 31) <= y.ends_on;
        DELETE FROM ontvangers o
         WHERE o.vereniging_id = v
           AND NOT EXISTS (SELECT FROM betalingen_aan_personen p WHERE p.vereniging_id = v AND p.ontvanger_id = o.id)
           AND NOT EXISTS (SELECT FROM ontvanger_jaren j WHERE j.vereniging_id = v AND j.ontvanger_id = o.id);
        DELETE FROM btw_aangiften a WHERE a.vereniging_id = v AND a.ends_on <= y.ends_on;
        UPDATE boekjaren b SET erased_on = today WHERE b.vereniging_id = v AND b.id = y.id;
    EXCEPTION WHEN foreign_key_violation THEN
        PERFORM set_config('opencash.retention_erase', '', true);
        RETURN QUERY SELECT 'referenced', NULL::bigint[], NULL::bigint[];
        RETURN;
    END;
    PERFORM set_config('opencash.retention_erase', '', true);

    RETURN QUERY SELECT 'erased', document_ids, bank_file_ids;
END $$;
REVOKE EXECUTE ON FUNCTION erase_boekjaar(bigint, date, bigint[]) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION erase_boekjaar(bigint, date, bigint[]) TO opencash;

-- Deletes entries a deleted boekjaar kept for their documents once the app found their own date
-- passed: their lines join the boekjaar's carried saldi first.
CREATE FUNCTION erase_kept_entries(entries bigint[], today date)
    RETURNS TABLE (outcome text, document_ids bigint[], bank_file_ids bigint[])
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    v bigint := current_vereniging();
    due bigint[];
BEGIN
    IF today IS NULL OR NOT isfinite(today) THEN
        RAISE EXCEPTION 'the day % is no finite date', today USING ERRCODE = 'invalid_parameter_value';
    END IF;
    IF vereniging_held(v) THEN
        RETURN QUERY SELECT 'held', NULL::bigint[], NULL::bigint[];
        RETURN;
    END IF;
    due := ARRAY(SELECT k.journal_entry_id FROM kept_entries k
                   JOIN boekjaren b ON b.vereniging_id = k.vereniging_id AND b.id = k.boekjaar_id
                  WHERE k.vereniging_id = v AND k.journal_entry_id = ANY (coalesce(entries, '{}'))
                    AND b.erased_on IS NOT NULL
                    FOR UPDATE OF k);
    PERFORM set_config('opencash.retention_erase', 'on', true);
    BEGIN
        INSERT INTO carried_saldi (vereniging_id, boekjaar_id, account_id, kostenplaats_id, subkostenplaats_id,
                                   btw_code, rgs_mutatie, rgs_version, amount)
            SELECT v, e.boekjaar_id, l.account_id, l.kostenplaats_id, l.subkostenplaats_id, l.btw_code, l.rgs_mutatie,
                   l.rgs_version, sum(l.amount)
              FROM journal_lines l
              JOIN journal_entries e ON e.vereniging_id = l.vereniging_id AND e.id = l.journal_entry_id
             WHERE l.vereniging_id = v AND l.journal_entry_id = ANY (due)
             GROUP BY e.boekjaar_id, l.account_id, l.kostenplaats_id, l.subkostenplaats_id, l.btw_code, l.rgs_mutatie, l.rgs_version
            HAVING sum(l.amount) <> 0;
        SELECT e.document_ids, e.bank_file_ids INTO document_ids, bank_file_ids
          FROM erase_entries(v, due, '{}',
                             (SELECT max(b.ends_on) FROM boekjaren b
                               WHERE b.vereniging_id = v AND b.erased_on IS NOT NULL)) e;
    EXCEPTION WHEN foreign_key_violation THEN
        PERFORM set_config('opencash.retention_erase', '', true);
        RETURN QUERY SELECT 'referenced', NULL::bigint[], NULL::bigint[];
        RETURN;
    END;
    PERFORM set_config('opencash.retention_erase', '', true);

    RETURN QUERY SELECT 'erased', document_ids, bank_file_ids;
END $$;
REVOKE EXECUTE ON FUNCTION erase_kept_entries(bigint[], date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION erase_kept_entries(bigint[], date) TO opencash;

-- The closed file of a switch holds the boekjaar before the first one in OpenCash, so it goes on
-- its own date, before that first boekjaar: 7 years after its end, then the export year. Its
-- accounts and codes go with it once no line of the current file uses them; the switch and the
-- current file go with the first boekjaar (erase_boekjaar).
-- NOTE: BW 2:10 lid 3 and AWR art. 52 lid 4 (7 years); docs/ARCHITECTURE.md 4.11 (the export year).
CREATE POLICY retention ON xaf_files FOR SELECT TO opencash_owner
    USING (current_setting('opencash.retention_due', true) = 'on');

CREATE FUNCTION erase_xaf_file(closed bigint, today date) RETURNS text
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    v bigint := current_vereniging();
    f xaf_files;
BEGIN
    IF today IS NULL OR NOT isfinite(today) THEN
        RAISE EXCEPTION 'the day % is no finite date', today USING ERRCODE = 'invalid_parameter_value';
    END IF;
    SELECT * INTO f FROM xaf_files x WHERE x.vereniging_id = v AND x.id = closed AND x.kind = 'afgesloten' FOR UPDATE;
    IF NOT FOUND THEN
        RETURN 'erased_before';
    ELSIF today <= (f.ends_on + interval '8 years')::date THEN
        RETURN 'not_due';
    ELSIF vereniging_held(v) THEN
        RETURN 'held';
    END IF;

    PERFORM set_config('opencash.retention_erase', 'on', true);
    DELETE FROM xaf_lines x WHERE x.vereniging_id = v AND x.xaf_file_id = f.id;
    DELETE FROM xaf_files x WHERE x.vereniging_id = v AND x.id = f.id;
    DELETE FROM xaf_accounts a
     WHERE a.vereniging_id = v AND a.xaf_switch_id = f.xaf_switch_id
       AND NOT EXISTS (SELECT FROM xaf_lines x WHERE x.vereniging_id = v AND x.xaf_account_id = a.id);
    DELETE FROM xaf_codes c
     WHERE c.vereniging_id = v AND c.xaf_switch_id = f.xaf_switch_id
       AND NOT EXISTS (SELECT FROM xaf_lines x
                        WHERE x.vereniging_id = v AND c.id IN (x.cost_id, x.project_id, x.vat_id));
    PERFORM set_config('opencash.retention_erase', '', true);

    RETURN 'erased';
END $$;
REVOKE EXECUTE ON FUNCTION erase_xaf_file(bigint, date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION erase_xaf_file(bigint, date) TO opencash;

-- The scheduled run finds the verenigingen with a boekjaar or a closed file whose first notice is
-- due, three months before its retention ends, or with kept entries. It answers ids alone.
CREATE POLICY retention ON boekjaren FOR SELECT TO opencash_owner
    USING (current_setting('opencash.retention_due', true) = 'on');
CREATE FUNCTION verenigingen_with_retention_due(today date) RETURNS SETOF bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    IF today IS NULL OR NOT isfinite(today) THEN
        RAISE EXCEPTION 'the day % is no finite date', today USING ERRCODE = 'invalid_parameter_value';
    END IF;
    PERFORM set_config('opencash.retention_due', 'on', true);
    RETURN QUERY SELECT b.vereniging_id FROM boekjaren b
        WHERE b.erased_on IS NULL AND (b.ends_on + interval '8 years' - interval '3 months')::date <= today
        UNION
        SELECT k.vereniging_id FROM kept_entries k
        UNION
        SELECT f.vereniging_id FROM xaf_files f
         WHERE f.kind = 'afgesloten' AND (f.ends_on + interval '8 years' - interval '3 months')::date <= today;
    PERFORM set_config('opencash.retention_due', '', true);
END $$;
REVOKE EXECUTE ON FUNCTION verenigingen_with_retention_due(date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION verenigingen_with_retention_due(date) TO opencash;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(HOLDS).unprepared().await?;
    tx.schema()
        .create("carried_saldi", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            // The deleted boekjaar the saldo comes from.
            table.foreign_id("boekjaar_id");
            table.foreign_id("account_id");
            table.foreign_id("kostenplaats_id").nullable();
            table.foreign_id("subkostenplaats_id").nullable();
            table.text("btw_code").nullable();
            table.text("rgs_mutatie").nullable();
            // The RGS release the mutatie code belongs to.
            table.text("rgs_version").nullable();
            table.big_integer("amount");
            table.timestamp_tz("carried_at").use_current();
            table
                .foreign(["vereniging_id", "boekjaar_id"])
                .references("boekjaren", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "account_id"])
                .references("accounts", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "kostenplaats_id"])
                .references("kostenplaatsen", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "kostenplaats_id", "subkostenplaats_id"])
                .references("subkostenplaatsen", ["vereniging_id", "kostenplaats_id", "id"]);
            table.foreign(["btw_code"]).references("btw_codes", ["code"]);
            table.index(["vereniging_id", "boekjaar_id"]);
            table.check("carried_saldi_amount_check", db::raw!("amount <> 0"));
        })
        .await?;
    tx.schema()
        .create("retention_notices", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("boekjaar_id");
            // A notice about a kept entry names it, and one about the closed file of a switch names
            // that file, under the boekjaar the file opens; a notice about a boekjaar names neither.
            table.foreign_id("journal_entry_id").nullable();
            table.foreign_id("xaf_file_id").nullable();
            table.date("sent_on");
            table
                .foreign(["vereniging_id", "boekjaar_id"])
                .references("boekjaren", ["vereniging_id", "id"])
                .cascade_on_delete();
            table
                .foreign(["vereniging_id", "journal_entry_id"])
                .references("journal_entries", ["vereniging_id", "id"])
                .cascade_on_delete();
            table
                .foreign(["vereniging_id", "xaf_file_id"])
                .references("xaf_files", ["vereniging_id", "id"])
                .cascade_on_delete();
            table.check(
                "retention_notices_subject_check",
                db::raw!("journal_entry_id IS NULL OR xaf_file_id IS NULL"),
            );
        })
        .await?;
    // The schema builder has no NULLS NOT DISTINCT: one notice per boekjaar, kept entry or file.
    tx.query(
        "ALTER TABLE retention_notices ADD CONSTRAINT retention_notices_once
             UNIQUE NULLS NOT DISTINCT (vereniging_id, boekjaar_id, journal_entry_id, xaf_file_id)",
    )
    .unprepared()
    .await?;
    // The entries a deleted boekjaar kept because a document of them is still current; each goes
    // on its own date.
    tx.schema()
        .create("kept_entries", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("journal_entry_id");
            table.foreign_id("boekjaar_id");
            table.date("kept_on");
            table.unique(["vereniging_id", "journal_entry_id"]);
            table
                .foreign(["vereniging_id", "journal_entry_id"])
                .references("journal_entries", ["vereniging_id", "id"])
                .cascade_on_delete();
            table
                .foreign(["vereniging_id", "boekjaar_id"])
                .references("boekjaren", ["vereniging_id", "id"]);
        })
        .await?;
    // The files of a deleted boekjaar leave the storage after the commit; a row waits until its
    // file is gone, so a later run finishes what a failed one left.
    tx.schema()
        .create("retention_deletions", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.text("path");
        })
        .await?;
    tx.query(LEDGER).unprepared().await?;
    tx.query(ERASE).unprepared().await?;

    Ok(())
}
