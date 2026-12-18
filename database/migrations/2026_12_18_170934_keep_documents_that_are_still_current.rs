// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// A document stays as long as it is current: the penningmeester sets until when ("Actueel tot") or
// that it still runs, on any document, linked or not; nothing else of a linked document changes.
// NOTE: Belastingdienst, "Hoelang moet u gegevens bewaren?": the term starts once a document is no
// longer current; docs/ARCHITECTURE.md 4.11.
const CURRENT: &str = "
CREATE OR REPLACE FUNCTION documents_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF TG_OP = 'UPDATE'
        AND to_jsonb(NEW) - 'current_until' - 'current_open' = to_jsonb(OLD) - 'current_until' - 'current_open' THEN
        RETURN NEW;
    END IF;
    IF TG_OP = 'UPDATE' AND OLD.journal_entry_id IS NULL AND NEW.journal_entry_id IS NOT NULL
        AND (NEW.id, NEW.vereniging_id, NEW.uploaded_by, NEW.uploaded_at, NEW.name, NEW.pages, NEW.cents, NEW.dated_on,
             NEW.counterparty)
            IS NOT DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.uploaded_by, OLD.uploaded_at, OLD.name, OLD.pages,
             OLD.cents, OLD.dated_on, OLD.counterparty) THEN
        RETURN NEW;
    END IF;
    IF TG_OP = 'UPDATE' AND OLD.journal_entry_id IS NULL AND NEW.journal_entry_id IS NULL
        AND (NEW.id, NEW.vereniging_id, NEW.uploaded_by, NEW.uploaded_at, NEW.name, NEW.pages)
            IS NOT DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.uploaded_by, OLD.uploaded_at, OLD.name, OLD.pages) THEN
        RETURN NEW;
    END IF;
    -- A replacement of the data key re-encrypts the name and counterparty, as the rekey user only.
    IF TG_OP = 'UPDATE' AND current_user = 'opencash_rekey'
        AND (NEW.id, NEW.vereniging_id, NEW.uploaded_by, NEW.uploaded_at, NEW.pages, NEW.journal_entry_id, NEW.cents,
             NEW.dated_on)
            IS NOT DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.uploaded_by, OLD.uploaded_at, OLD.pages,
             OLD.journal_entry_id, OLD.cents, OLD.dated_on) THEN
        RETURN NEW;
    END IF;
    IF TG_OP = 'DELETE' AND OLD.journal_entry_id IS NULL THEN
        RETURN OLD;
    END IF;
    RAISE EXCEPTION 'a document is only linked once, and a linked document is kept'
        USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = 'documents_kept';
END $$;

ALTER TABLE kept_entries ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON kept_entries USING (vereniging_id = current_vereniging());
CREATE POLICY retention ON kept_entries FOR SELECT TO opencash_owner
    USING (current_setting('opencash.retention_due', true) = 'on');
REVOKE INSERT, UPDATE, DELETE ON kept_entries FROM opencash;

ALTER TABLE retention_notices DROP CONSTRAINT retention_notices_vereniging_id_boekjaar_id_notice_unique;
ALTER TABLE retention_notices ADD CONSTRAINT retention_notices_once
    UNIQUE NULLS NOT DISTINCT (vereniging_id, boekjaar_id, journal_entry_id, notice);

DROP TRIGGER kept ON assets;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON assets
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION assets_kept();
DROP TRIGGER kept ON asset_depreciations;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON asset_depreciations
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION asset_depreciations_kept();
";

// Deletes `entries` with what hangs on them: their paid declaraties and the payment files left
// empty, their documents and those in `bonnen`, their bank lines, the assets bought in them with
// every depreciation of those assets, and the bank statements and files up to `upto` that hold no
// line any more. Only the owner's own functions call it, with the flag of `retention_erasing()`
// set; a row something kept still refers to stops it with a foreign key violation.
const ERASE: &str = "
CREATE FUNCTION erase_entries(v bigint, entries bigint[], bonnen bigint[], upto date)
    RETURNS TABLE (document_ids bigint[], bank_file_ids bigint[])
    LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
DECLARE
    paid bigint[];
    gone_assets bigint[];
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
    DELETE FROM journal_lines l WHERE l.vereniging_id = v AND l.journal_entry_id = ANY (entries);
    DELETE FROM journal_entries e WHERE e.vereniging_id = v AND e.id = ANY (entries);

    RETURN NEXT;
END $$;
REVOKE EXECUTE ON FUNCTION erase_entries(bigint, bigint[], bigint[], date) FROM PUBLIC;

DROP FUNCTION erase_boekjaar(bigint, date);
CREATE FUNCTION erase_boekjaar(boekjaar bigint, today date, keep bigint[])
    RETURNS TABLE (outcome text, document_ids bigint[], bank_file_ids bigint[])
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    v bigint := current_vereniging();
    y boekjaren;
    kept bigint[];
    entries bigint[];
    bonnen bigint[];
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
                                   btw_code, rgs_mutatie, amount)
            SELECT v, y.id, l.account_id, l.kostenplaats_id, l.subkostenplaats_id, l.btw_code, l.rgs_mutatie,
                   sum(l.amount)
              FROM ledger_lines l
             WHERE l.vereniging_id = v AND l.boekjaar_id = y.id
               AND (l.journal_entry_id IS NULL OR l.journal_entry_id <> ALL (kept))
             GROUP BY l.account_id, l.kostenplaats_id, l.subkostenplaats_id, l.btw_code, l.rgs_mutatie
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
        DELETE FROM xaf_lines x
         WHERE x.vereniging_id = v
           AND x.xaf_file_id IN (SELECT f.id FROM xaf_files f JOIN xaf_switches s ON s.vereniging_id = f.vereniging_id
                                                                                AND s.id = f.xaf_switch_id
                                  WHERE f.vereniging_id = v AND s.boekjaar_id = y.id);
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
        DELETE FROM begrotingen g WHERE g.vereniging_id = v AND g.boekjaar_id = y.id;
        DELETE FROM boekjaar_reopenings r WHERE r.vereniging_id = v AND r.boekjaar_id = y.id;
        SELECT e.document_ids, e.bank_file_ids INTO document_ids, bank_file_ids
          FROM erase_entries(v, entries, coalesce(bonnen, '{}'), y.ends_on) e;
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
                                   btw_code, rgs_mutatie, amount)
            SELECT v, e.boekjaar_id, l.account_id, l.kostenplaats_id, l.subkostenplaats_id, l.btw_code, l.rgs_mutatie,
                   sum(l.amount)
              FROM journal_lines l
              JOIN journal_entries e ON e.vereniging_id = l.vereniging_id AND e.id = l.journal_entry_id
             WHERE l.vereniging_id = v AND l.journal_entry_id = ANY (due)
             GROUP BY e.boekjaar_id, l.account_id, l.kostenplaats_id, l.subkostenplaats_id, l.btw_code, l.rgs_mutatie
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

-- The scheduled run also visits a vereniging whose deleted boekjaren kept entries.
CREATE OR REPLACE FUNCTION verenigingen_with_retention_due(today date) RETURNS SETOF bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    IF today IS NULL OR NOT isfinite(today) THEN
        RAISE EXCEPTION 'the day % is no finite date', today USING ERRCODE = 'invalid_parameter_value';
    END IF;
    PERFORM set_config('opencash.retention_due', 'on', true);
    RETURN QUERY SELECT b.vereniging_id FROM boekjaren b
        WHERE b.erased_on IS NULL AND (b.ends_on + interval '8 years' - interval '3 months')::date <= today
        UNION
        SELECT k.vereniging_id FROM kept_entries k;
    PERFORM set_config('opencash.retention_due', '', true);
END $$;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("documents", |table| {
            // The last day the document is current, or that it still runs; neither for most.
            table.date("current_until").nullable();
            table.boolean("current_open").default(false);
            table.check(
                "documents_current_check",
                db::raw!("NOT (current_open AND current_until IS NOT NULL)"),
            );
        })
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
    // A notice about a kept entry names it; a notice about a boekjaar names none.
    tx.schema()
        .alter("retention_notices", |table| {
            table.foreign_id("journal_entry_id").nullable();
            table
                .foreign(["vereniging_id", "journal_entry_id"])
                .references("journal_entries", ["vereniging_id", "id"])
                .cascade_on_delete();
        })
        .await?;
    tx.query(CURRENT).unprepared().await?;
    tx.query(ERASE).unprepared().await?;

    Ok(())
}
