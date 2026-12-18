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

DROP VIEW admin_verenigingen;
CREATE VIEW admin_verenigingen WITH (security_barrier) AS
    SELECT v.id, v.name, v.slug, v.status,
        (SELECT count(*) FROM users u WHERE u.vereniging_id = v.id) AS users,
        (SELECT count(*) FROM journal_entries e WHERE e.vereniging_id = v.id) AS journal_entries,
        (SELECT count(*) FROM documents d WHERE d.vereniging_id = v.id) AS documents,
        (v.leaves_on IS NOT NULL OR v.liquidation_ended_on IS NOT NULL
            OR v.status = 'rejected' OR v.suspended_from IS NOT DISTINCT FROM 'rejected') AS leaving,
        s.submitted_at, coalesce(v.kvk_number, s.kvk_number) AS kvk_number, s.kvk_check, s.city,
        s.sign_in, s.email_domain, s.board_role, s.about, s.link, s.fast_lane,
        s.kind, s.btw_plichtig,
        coalesce((SELECT h.action = 'hold_started' FROM admin_audit_records h
                   WHERE h.vereniging_id = v.id AND h.action IN ('hold_started', 'hold_lifted')
                   ORDER BY h.seq DESC LIMIT 1), false) AS held
    FROM verenigingen v LEFT JOIN signups s ON s.vereniging_id = v.id;
REVOKE ALL ON admin_verenigingen FROM opencash;
GRANT SELECT ON admin_verenigingen TO opencash_admin;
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

CREATE OR REPLACE VIEW ledger_lines WITH (security_invoker = true) AS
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
 WHERE s.journal_entry_id IS NOT NULL AND NOT x.opening
UNION ALL
SELECT c.vereniging_id, c.id, NULL, NULL, 'c' || c.id, c.boekjaar_id, y.ends_on, NULL, NULL, false, false, false,
       c.account_id, c.kostenplaats_id, c.subkostenplaats_id, c.amount, c.btw_code, c.rgs_mutatie
  FROM carried_saldi c
  JOIN boekjaren y ON y.vereniging_id = c.vereniging_id AND y.id = c.boekjaar_id;

CREATE OR REPLACE FUNCTION account_holds_balance(account accounts) RETURNS boolean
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
";

// The triggers that keep the books stand aside only inside erase_boekjaar: it runs as the owner
// and sets its own flag, and the app's user can never become the owner. An unset flag reads as
// NULL, so the function never returns NULL, which would let a WHEN skip the trigger.
// NOTE: PostgreSQL 18 documentation, CREATE TRIGGER (a statement trigger's WHEN refers to no
// column) and SET CONSTRAINTS (only a deferrable constraint waits for the commit).
const KEEPERS: &str = "
CREATE FUNCTION retention_erasing() RETURNS boolean LANGUAGE sql STABLE
    RETURN current_user = 'opencash_owner'
        AND current_setting('opencash.retention_erase', true) IS NOT DISTINCT FROM 'on';

DROP TRIGGER posted ON journal_entries;
CREATE TRIGGER posted BEFORE DELETE OR TRUNCATE ON journal_entries
    FOR EACH STATEMENT WHEN (NOT retention_erasing()) EXECUTE FUNCTION journal_posted();
DROP TRIGGER posted ON journal_lines;
CREATE TRIGGER posted BEFORE UPDATE OR DELETE OR TRUNCATE ON journal_lines
    FOR EACH STATEMENT WHEN (NOT retention_erasing()) EXECUTE FUNCTION journal_posted();
DROP TRIGGER final ON boekjaren;
CREATE TRIGGER final BEFORE UPDATE OR DELETE ON boekjaren
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION boekjaar_final();
DROP TRIGGER closed ON boekjaar_accounts;
CREATE TRIGGER closed BEFORE UPDATE OR DELETE ON boekjaar_accounts
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION boekjaar_account_closed();
DROP TRIGGER adopted ON begrotingen;
CREATE TRIGGER adopted BEFORE UPDATE OR DELETE ON begrotingen
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION begroting_adopted();
DROP TRIGGER adopted ON begroting_regels;
CREATE TRIGGER adopted BEFORE INSERT OR UPDATE OR DELETE ON begroting_regels
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION begroting_regel_adopted();
DROP TRIGGER kept ON documents;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON documents
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION documents_kept();
DROP TRIGGER kept ON declaraties;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON declaraties
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION declaraties_kept();
DROP TRIGGER kept ON bank_lines;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON bank_lines
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION bank_lines_kept();
DROP TRIGGER kept ON bank_files;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON bank_files
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION bank_files_kept();
DROP TRIGGER kept ON payment_files;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON payment_files
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION payment_files_kept();
DROP TRIGGER kept ON payment_file_declaraties;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON payment_file_declaraties
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION payment_files_kept();
DROP TRIGGER kept ON xaf_switches;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON xaf_switches
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION xaf_switch_kept();
DROP TRIGGER kept ON xaf_files;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON xaf_files
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION xaf_part_kept();
DROP TRIGGER kept ON xaf_accounts;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON xaf_accounts
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION xaf_part_kept();
DROP TRIGGER kept ON xaf_codes;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON xaf_codes
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION xaf_part_kept();
DROP TRIGGER kept ON xaf_lines;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON xaf_lines
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION xaf_part_kept();
";

// Deletes the oldest boekjaar of the current vereniging once its retention ended: kept 7 years
// after its end, then 1 year for the export only. Its row stays with its dates, the RGS codes it
// closed with and its carried saldi. A boekjaar that something kept still refers to (a later
// correction, an unpaid declaratie) waits; so does every boekjaar under a hold. Open items stay:
// an unlinked document, a declaratie not yet decided or paid, a bank line still to process.
// `today` is the app's date in the Netherlands, as its clock is injected for the tests.
// NOTE: BW 2:10 lid 3, AWR art. 52 lid 4 and docs/ARCHITECTURE.md 4.11 (owner, 2026-12-15).
const ERASE: &str = "
CREATE FUNCTION erase_boekjaar(boekjaar bigint, today date)
    RETURNS TABLE (outcome text, document_ids bigint[], bank_file_ids bigint[])
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    v bigint := current_vereniging();
    y boekjaren;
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

    PERFORM set_config('opencash.retention_erase', 'on', true);
    BEGIN
        INSERT INTO carried_saldi (vereniging_id, boekjaar_id, account_id, kostenplaats_id, subkostenplaats_id,
                                   btw_code, rgs_mutatie, amount)
            SELECT v, y.id, l.account_id, l.kostenplaats_id, l.subkostenplaats_id, l.btw_code, l.rgs_mutatie,
                   sum(l.amount)
              FROM ledger_lines l
             WHERE l.vereniging_id = v AND l.boekjaar_id = y.id
             GROUP BY l.account_id, l.kostenplaats_id, l.subkostenplaats_id, l.btw_code, l.rgs_mutatie
            HAVING sum(l.amount) <> 0;
        entries := ARRAY(SELECT e.id FROM journal_entries e WHERE e.vereniging_id = v AND e.boekjaar_id = y.id);
        -- A payment file goes with the last of its declaraties.
        DELETE FROM payment_file_declaraties p
         WHERE p.vereniging_id = v
           AND p.declaratie_id IN (
               SELECT d.id FROM declaraties d
                WHERE d.vereniging_id = v
                  AND ((d.status = 'uitbetaald' AND d.journal_entry_id = ANY (entries) AND d.paid_entry_id = ANY (entries))
                       OR (d.status = 'afgewezen' AND (d.decided_at AT TIME ZONE 'Europe/Amsterdam')::date <= y.ends_on)));
        DELETE FROM payment_files f
         WHERE f.vereniging_id = v
           AND NOT EXISTS (SELECT FROM payment_file_declaraties p WHERE p.vereniging_id = v AND p.payment_file_id = f.id);
        WITH gone AS (
            DELETE FROM declaraties d
             WHERE d.vereniging_id = v
               AND ((d.status = 'uitbetaald' AND d.journal_entry_id = ANY (entries) AND d.paid_entry_id = ANY (entries))
                    OR (d.status = 'afgewezen' AND (d.decided_at AT TIME ZONE 'Europe/Amsterdam')::date <= y.ends_on))
            RETURNING d.document_id)
        SELECT array_agg(document_id) INTO bonnen FROM gone WHERE document_id IS NOT NULL;
        WITH gone AS (
            DELETE FROM documents d
             WHERE d.vereniging_id = v
               AND (d.journal_entry_id = ANY (entries) OR (d.journal_entry_id IS NULL AND d.id = ANY (bonnen)))
            RETURNING d.id)
        SELECT array_agg(id) INTO document_ids FROM gone;
        DELETE FROM bank_lines l WHERE l.vereniging_id = v AND l.journal_entry_id = ANY (entries);
        DELETE FROM bank_statements s
         WHERE s.vereniging_id = v AND s.closing_on <= y.ends_on
           AND NOT EXISTS (SELECT FROM bank_lines l WHERE l.vereniging_id = v AND l.bank_statement_id = s.id);
        WITH gone AS (
            DELETE FROM bank_files f
             WHERE f.vereniging_id = v AND f.ends_on <= y.ends_on
               AND NOT EXISTS (SELECT FROM bank_lines l
                                WHERE l.vereniging_id = v AND l.booked_on BETWEEN f.starts_on AND f.ends_on)
            RETURNING f.id)
        SELECT array_agg(id) INTO bank_file_ids FROM gone;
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
        DELETE FROM journal_lines l WHERE l.vereniging_id = v AND l.journal_entry_id = ANY (entries);
        DELETE FROM journal_entries e WHERE e.vereniging_id = v AND e.id = ANY (entries);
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
REVOKE EXECUTE ON FUNCTION erase_boekjaar(bigint, date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION erase_boekjaar(bigint, date) TO opencash;

-- The scheduled run finds the verenigingen with a boekjaar whose first notice is due: three months
-- before its retention ends. It answers ids alone.
CREATE POLICY retention ON boekjaren FOR SELECT TO opencash_owner
    USING (current_setting('opencash.retention_due', true) = 'on');
CREATE FUNCTION verenigingen_with_retention_due(today date) RETURNS SETOF bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    IF today IS NULL OR NOT isfinite(today) THEN
        RAISE EXCEPTION 'the day % is no finite date', today USING ERRCODE = 'invalid_parameter_value';
    END IF;
    PERFORM set_config('opencash.retention_due', 'on', true);
    RETURN QUERY SELECT DISTINCT b.vereniging_id FROM boekjaren b
        WHERE b.erased_on IS NULL AND (b.ends_on + interval '8 years' - interval '3 months')::date <= today;
    PERFORM set_config('opencash.retention_due', '', true);
END $$;
REVOKE EXECUTE ON FUNCTION verenigingen_with_retention_due(date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION verenigingen_with_retention_due(date) TO opencash;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("admin_audit_records", |table| {
            table.drop_check("admin_audit_records_action_check");
            table.drop_check("admin_audit_records_decision_check");
            table.check(
                "admin_audit_records_action_check",
                db::raw!(
                    "action IN ('signed_in', 'signed_out', 'vereniging_viewed', 'vereniging_suspended', 'suspension_lifted',
                                'deletion_started', 'hold_started', 'hold_lifted')"
                ),
            );
            // NOTE: docs/ARCHITECTURE.md 4.14: only the bestuur decides, a hold included.
            table.check(
                "admin_audit_records_decision_check",
                db::raw!(
                    "action NOT IN ('vereniging_suspended', 'suspension_lifted', 'deletion_started', 'hold_started', 'hold_lifted')
                     OR (role = 'bestuur' AND vereniging_id IS NOT NULL)"
                ),
            );
        })
        .await?;
    tx.query(HOLDS).unprepared().await?;
    // The day the retention schedule deleted the boekjaar; its row stays for the boekjaren after it.
    tx.schema()
        .alter("boekjaren", |table| {
            table.date("erased_on").nullable();
        })
        .await?;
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
            table.text("notice");
            table.date("sent_on");
            table.unique(["vereniging_id", "boekjaar_id", "notice"]);
            table
                .foreign(["vereniging_id", "boekjaar_id"])
                .references("boekjaren", ["vereniging_id", "id"])
                .cascade_on_delete();
            table.check(
                "retention_notices_notice_check",
                db::raw!("notice IN ('three_months', 'one_month', 'one_week')"),
            );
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
    tx.query(KEEPERS).unprepared().await?;
    tx.query(ERASE).unprepared().await?;

    Ok(())
}
