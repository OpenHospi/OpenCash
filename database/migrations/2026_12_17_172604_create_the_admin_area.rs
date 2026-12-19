// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: OWASP ASVS 5.0 16.4.2: the admin audit log is append-only and hash-chained in the
// database, so no write skips the chain; the actor is a Google `sub`, an id rather than a name.
const CHAIN: &str = "
CREATE FUNCTION admin_audit_hash(previous bytea, record admin_audit_records) RETURNS bytea LANGUAGE sql STABLE
    RETURN sha256(coalesce(previous, '') || convert_to(jsonb_strip_nulls(
        to_jsonb(record) - 'hash' || jsonb_build_object('at', extract(epoch FROM record.at))
    )::text, 'UTF8'));

CREATE FUNCTION admin_audit_records_chain() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
DECLARE
    previous admin_audit_records;
BEGIN
    PERFORM pg_advisory_xact_lock('admin_audit_records'::regclass::oid::bigint);
    SELECT * INTO previous FROM admin_audit_records ORDER BY seq DESC LIMIT 1;
    NEW.seq := coalesce(previous.seq, 0) + 1;
    NEW.hash := admin_audit_hash(previous.hash, NEW);
    RETURN NEW;
END $$;

CREATE FUNCTION admin_audit_records_append_only() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    RAISE EXCEPTION 'admin audit records are append-only' USING ERRCODE = 'insufficient_privilege';
END $$;

-- Only the admin user reads or appends; the app's user and the owner see no row.
ALTER TABLE admin_audit_records ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY admin ON admin_audit_records TO opencash_admin USING (true) WITH CHECK (true);

CREATE TRIGGER chain BEFORE INSERT ON admin_audit_records
    FOR EACH ROW EXECUTE FUNCTION admin_audit_records_chain();
CREATE TRIGGER append_only BEFORE UPDATE OR DELETE OR TRUNCATE ON admin_audit_records
    FOR EACH STATEMENT EXECUTE FUNCTION admin_audit_records_append_only();
";

// A suspension is written as its audit record; this trigger, run as the owner inside the
// vereniging's scope, sets the status in the same transaction, so the admin user holds no right on
// verenigingen and no suspension goes unrecorded.
const SUSPEND: &str = "
CREATE FUNCTION admin_audit_records_suspend() RETURNS trigger LANGUAGE plpgsql
    SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.vereniging_id', NEW.vereniging_id::text, true);
    UPDATE verenigingen SET status = 'suspended' WHERE id = NEW.vereniging_id AND status <> 'suspended';
    IF NOT FOUND THEN
        RAISE EXCEPTION 'vereniging % is unknown or already suspended', NEW.vereniging_id
            USING ERRCODE = 'check_violation';
    END IF;
    PERFORM set_config('opencash.vereniging_id', '', true);
    RETURN NULL;
END $$;

CREATE TRIGGER suspend AFTER INSERT ON admin_audit_records
    FOR EACH ROW WHEN (NEW.action = 'vereniging_suspended') EXECUTE FUNCTION admin_audit_records_suspend();
";

// The metadata the admin user reads. The view runs as its owner, whose policies on these four tables
// show every row only while the admin user's own connection reads through the view: that user has no
// privilege on the tables, so the view's columns and counts are all it gets.
// NOTE: PostgreSQL 18 documentation, CREATE VIEW (a view checks the privileges and row security
// policies of its owner) and 9.27 (session_user is the user that connected).
const METADATA: &str = "
CREATE VIEW admin_verenigingen WITH (security_barrier) AS
    SELECT v.id, v.name, v.status,
        (SELECT count(*) FROM users u WHERE u.vereniging_id = v.id) AS users,
        (SELECT count(*) FROM journal_entries e WHERE e.vereniging_id = v.id) AS journal_entries,
        (SELECT count(*) FROM documents d WHERE d.vereniging_id = v.id) AS documents
    FROM verenigingen v;

CREATE POLICY admin_metadata ON verenigingen FOR SELECT TO opencash_owner USING (session_user = 'opencash_admin');
CREATE POLICY admin_metadata ON users FOR SELECT TO opencash_owner USING (session_user = 'opencash_admin');
CREATE POLICY admin_metadata ON journal_entries FOR SELECT TO opencash_owner USING (session_user = 'opencash_admin');
CREATE POLICY admin_metadata ON documents FOR SELECT TO opencash_owner USING (session_user = 'opencash_admin');
";

// The default privileges give the app's user every new table; the admin area is the admin user's
// alone, which reads the view and the log and only appends to the log.
const GRANTS: &str = "
REVOKE ALL ON admin_audit_records, admin_verenigingen FROM opencash;
REVOKE ALL ON SEQUENCE admin_audit_records_id_seq FROM opencash;
GRANT SELECT ON admin_verenigingen TO opencash_admin;
GRANT SELECT, INSERT (actor, role, action, vereniging_id) ON admin_audit_records TO opencash_admin;
GRANT USAGE ON SEQUENCE admin_audit_records_id_seq TO opencash_admin;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("admin_audit_records", |table| {
            table.id();
            table.big_integer("seq").unique();
            table.timestamp_tz("at").use_current();
            table.text("actor");
            table.text("role");
            table.text("action");
            // No foreign key: the deletion of a vereniging leaves the admin log whole.
            table.big_integer("vereniging_id").nullable();
            table.binary("hash");
            table.check(
                "admin_audit_records_role_check",
                db::raw!("role IN ('support', 'bestuur', 'schedule')"),
            );
            // Only the scheduled exit deletion writes the deletion of a key, and it writes nothing else.
            table.check(
                "admin_audit_records_schedule_check",
                db::raw!(
                    "(role = 'schedule') = (action = 'key_deleted')
                     AND (action <> 'key_deleted' OR (actor = 'exit.delete' AND vereniging_id IS NOT NULL))"
                ),
            );
            table.check(
                "admin_audit_records_action_check",
                db::raw!(
                    "action IN ('signed_in', 'signed_out', 'vereniging_viewed', 'vereniging_suspended')"
                ),
            );
            // NOTE: docs/ARCHITECTURE.md 4.1 and 4.4: only the bestuur suspends.
            table.check(
                "admin_audit_records_decision_check",
                db::raw!(
                    "action <> 'vereniging_suspended' OR (role = 'bestuur' AND vereniging_id IS NOT NULL)"
                ),
            );
            table.check(
                "admin_audit_records_viewed_check",
                db::raw!("action <> 'vereniging_viewed' OR vereniging_id IS NOT NULL"),
            );
        })
        .await?;
    // The schema builder has no triggers, views, policies or grants.
    tx.query(CHAIN).unprepared().await?;
    tx.query(SUSPEND).unprepared().await?;
    tx.query(METADATA).unprepared().await?;
    tx.query(GRANTS).unprepared().await?;

    Ok(())
}
