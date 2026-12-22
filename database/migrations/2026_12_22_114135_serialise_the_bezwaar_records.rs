// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// A bezwaar record takes its id under its vereniging's lock, so the newest bezwaar record, which
// `objection_received_on` and the admin view read, is the last one committed. Row-level security
// binds the owner too, so the lock takes the record's scope. The `object` trigger checks and
// applies the record after the insert, under the same lock.
// NOTE: PostgreSQL 18 documentation, 13.3.2 (row-level locks): FOR NO KEY UPDATE waits for
// another's lock until it commits.
const BEZWAREN: &str = "
CREATE FUNCTION admin_audit_records_object_id() RETURNS trigger LANGUAGE plpgsql
    SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    scope text := current_setting('opencash.vereniging_id', true);
BEGIN
    PERFORM set_config('opencash.vereniging_id', NEW.vereniging_id::text, true);
    PERFORM FROM verenigingen WHERE id = NEW.vereniging_id FOR NO KEY UPDATE;
    PERFORM set_config('opencash.vereniging_id', coalesce(scope, ''), true);
    NEW.id := nextval(pg_get_serial_sequence('admin_audit_records', 'id'));
    RETURN NEW;
END $$;
REVOKE EXECUTE ON FUNCTION admin_audit_records_object_id() FROM PUBLIC;
CREATE TRIGGER object_id BEFORE INSERT ON admin_audit_records
    FOR EACH ROW WHEN (NEW.action IN ('objection_received', 'objection_upheld', 'objection_dismissed'))
    EXECUTE FUNCTION admin_audit_records_object_id();
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The schema builder has no trigger or function.
    tx.query(BEZWAREN).unprepared().await.map(drop)
}
