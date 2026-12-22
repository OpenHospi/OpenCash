// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// A hold starts only on a vereniging without one and is lifted only where one runs. Locking the
// vereniging's row queues two decisions on it, and the record takes its id under that lock, so the
// newest hold record, which `vereniging_held` reads, is the last one committed. Row-level security
// binds the owner too, so the lock takes the record's scope. The trigger's name sorts after
// hold_waits_for_exit_deletion, so a start takes the exit deletion's lock first, in the order
// `start_exit_deletion` takes both.
// NOTE: PostgreSQL 18 documentation, CREATE TRIGGER ("triggers are fired in alphabetical order by
// name") and 13.3.2 (row-level locks): FOR NO KEY UPDATE waits for another's lock until it commits.
const HOLDS: &str = "
CREATE FUNCTION admin_audit_records_hold() RETURNS trigger LANGUAGE plpgsql
    SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    scope text := current_setting('opencash.vereniging_id', true);
BEGIN
    PERFORM set_config('opencash.vereniging_id', NEW.vereniging_id::text, true);
    PERFORM FROM verenigingen WHERE id = NEW.vereniging_id FOR NO KEY UPDATE;
    PERFORM set_config('opencash.vereniging_id', coalesce(scope, ''), true);
    IF vereniging_held(NEW.vereniging_id) = (NEW.action = 'hold_started') THEN
        RAISE EXCEPTION 'the hold of vereniging % is already %', NEW.vereniging_id,
            CASE WHEN NEW.action = 'hold_started' THEN 'running' ELSE 'lifted' END
            USING ERRCODE = 'check_violation', CONSTRAINT = 'hold_changes';
    END IF;
    NEW.id := nextval(pg_get_serial_sequence('admin_audit_records', 'id'));
    RETURN NEW;
END $$;
REVOKE EXECUTE ON FUNCTION admin_audit_records_hold() FROM PUBLIC;
CREATE TRIGGER holds_change BEFORE INSERT ON admin_audit_records
    FOR EACH ROW WHEN (NEW.action IN ('hold_started', 'hold_lifted')) EXECUTE FUNCTION admin_audit_records_hold();
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The schema builder has no trigger or function.
    tx.query(HOLDS).unprepared().await.map(drop)
}
