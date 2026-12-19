// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The scheduled exit deletion runs as the app's user and reaches the owner's rights through these
// definer functions only. The first checks the exit, the hold and the daily cap and writes the
// admin record of the key's deletion; the app deletes the key in the same transaction. The second
// erases the rows only of a vereniging whose key went, with the triggers that keep the books off
// for that transaction alone. The owner sees the admin chain only while one of them runs, so the
// chain trigger finds the true previous record.
// NOTE: decision 4 on #759 (2026-12-18), docs/ARCHITECTURE.md 4.11 and 4.14; PostgreSQL 18
// documentation, ALTER TABLE ... DISABLE TRIGGER USER (only the owner may; a rollback undoes it).
const EXIT: &str = "
CREATE POLICY exit_deletion ON admin_audit_records TO opencash_owner
    USING (current_setting('opencash.exit_deletion', true) = 'on')
    WITH CHECK (current_setting('opencash.exit_deletion', true) = 'on' AND action = 'key_deleted');
ALTER POLICY admin ON admin_audit_records WITH CHECK (role <> 'schedule');

-- The run finds the verenigingen whose days passed; each is checked again in its own scope.
CREATE POLICY exit_due ON verenigingen FOR SELECT TO opencash_owner
    USING (current_setting('opencash.exit_due', true) = 'on');
CREATE FUNCTION verenigingen_to_delete(today date) RETURNS SETOF bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    IF today IS NULL OR NOT isfinite(today) THEN
        RAISE EXCEPTION 'the day % is no finite date', today USING ERRCODE = 'invalid_parameter_value';
    END IF;
    PERFORM set_config('opencash.exit_due', 'on', true);
    RETURN QUERY SELECT id FROM verenigingen
        WHERE least(leaves_on + 31, liquidation_ended_on + 91) <= today ORDER BY id;
    PERFORM set_config('opencash.exit_due', '', true);
END $$;
REVOKE ALL ON FUNCTION verenigingen_to_delete(date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION verenigingen_to_delete(date) TO opencash;

-- 30 days read-only after the end date, 90 after a vereffening; the day after them it goes.
CREATE FUNCTION start_exit_deletion(today date) RETURNS text
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    v bigint := current_vereniging();
    leaving verenigingen;
    outcome text;
BEGIN
    IF today IS NULL OR NOT isfinite(today) THEN
        RAISE EXCEPTION 'the day % is no finite date', today USING ERRCODE = 'invalid_parameter_value';
    END IF;
    SELECT * INTO leaving FROM verenigingen WHERE id = v FOR UPDATE;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'vereniging % does not exist', v USING ERRCODE = 'no_data_found';
    END IF;
    IF least(leaving.leaves_on + 31, leaving.liquidation_ended_on + 91) IS NULL
       OR least(leaving.leaves_on + 31, leaving.liquidation_ended_on + 91) > today THEN
        RETURN 'not_due';
    ELSIF vereniging_held(v) THEN
        RETURN 'held';
    END IF;
    PERFORM pg_advisory_xact_lock(hashtextextended('exit_deletion', 0));
    PERFORM set_config('opencash.exit_deletion', 'on', true);
    IF EXISTS (SELECT FROM admin_audit_records WHERE action = 'key_deleted' AND vereniging_id = v) THEN
        outcome := 'deleted_before';
    ELSIF (SELECT count(*) FROM admin_audit_records
            WHERE action = 'key_deleted' AND at > now() - interval '24 hours') >= 3 THEN
        outcome := 'capped';
    ELSE
        INSERT INTO admin_audit_records (actor, role, action, vereniging_id)
            VALUES ('exit.delete', 'schedule', 'key_deleted', v);
        outcome := 'deleting';
    END IF;
    PERFORM set_config('opencash.exit_deletion', '', true);
    RETURN outcome;
END $$;
REVOKE ALL ON FUNCTION start_exit_deletion(date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION start_exit_deletion(date) TO opencash;

CREATE FUNCTION erase_vereniging(tables text[]) RETURNS void
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    v bigint := current_vereniging();
    gone boolean;
    t text;
BEGIN
    PERFORM set_config('opencash.exit_deletion', 'on', true);
    gone := EXISTS (SELECT FROM admin_audit_records WHERE action = 'key_deleted' AND vereniging_id = v);
    PERFORM set_config('opencash.exit_deletion', '', true);
    IF NOT gone THEN
        RAISE EXCEPTION 'the key of vereniging % is not deleted', v USING ERRCODE = 'check_violation';
    ELSIF vereniging_held(v) THEN
        RAISE EXCEPTION 'an order to preserve the data of vereniging % runs', v USING ERRCODE = 'check_violation';
    END IF;
    FOREACH t IN ARRAY tables LOOP
        IF t LIKE 'admin\\_%' OR NOT EXISTS (SELECT FROM information_schema.columns c
                                             WHERE c.table_schema = 'public' AND c.table_name = t
                                               AND c.column_name = 'vereniging_id') THEN
            RAISE EXCEPTION '% is no table of a vereniging', t USING ERRCODE = 'invalid_parameter_value';
        END IF;
        EXECUTE format('ALTER TABLE %I DISABLE TRIGGER USER', t);
    END LOOP;
    ALTER TABLE verenigingen DISABLE TRIGGER USER;
    -- The sessions table of the framework knows the user, not the vereniging.
    DELETE FROM sessions WHERE user_id IN (SELECT id FROM users WHERE vereniging_id = v);
    FOREACH t IN ARRAY tables LOOP
        EXECUTE format('DELETE FROM %I WHERE vereniging_id = $1', t) USING v;
    END LOOP;
    -- The reasons of its suspensions go with it; the chained records hold ids only.
    DELETE FROM admin_audit_reasons WHERE record_id IN (SELECT id FROM admin_audit_records WHERE vereniging_id = v);
    DELETE FROM verenigingen WHERE id = v;
    -- The deferred foreign keys run now, as a table with pending trigger events stays as it is.
    SET CONSTRAINTS ALL IMMEDIATE;
    FOREACH t IN ARRAY tables LOOP
        EXECUTE format('ALTER TABLE %I ENABLE TRIGGER USER', t);
    END LOOP;
    ALTER TABLE verenigingen ENABLE TRIGGER USER;
END $$;
REVOKE ALL ON FUNCTION erase_vereniging(text[]) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION erase_vereniging(text[]) TO opencash;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("admin_audit_records", |table| {
            table.drop_check("admin_audit_records_role_check");
            table.drop_check("admin_audit_records_action_check");
            table.check(
                "admin_audit_records_role_check",
                db::raw!("role IN ('support', 'bestuur', 'schedule')"),
            );
            table.check(
                "admin_audit_records_action_check",
                db::raw!(
                    "action IN ('signed_in', 'signed_out', 'vereniging_viewed', 'vereniging_suspended', 'suspension_lifted',
                                'hold_started', 'hold_lifted', 'notice_sent', 'key_deleted')"
                ),
            );
            // Only the scheduled exit deletion writes the deletion of a key, and it writes nothing else.
            table.check(
                "admin_audit_records_schedule_check",
                db::raw!(
                    "(role = 'schedule') = (action = 'key_deleted')
                     AND (action <> 'key_deleted' OR (actor = 'exit.delete' AND vereniging_id IS NOT NULL))"
                ),
            );
        })
        .await?;
    // The schema builder has no policies or functions.
    tx.query(EXIT).unprepared().await?;

    Ok(())
}
