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
-- Only the scheduled exit deletion writes as `schedule`, through its own policy.
CREATE POLICY admin ON admin_audit_records TO opencash_admin USING (true) WITH CHECK (role <> 'schedule');

CREATE TRIGGER chain BEFORE INSERT ON admin_audit_records
    FOR EACH ROW EXECUTE FUNCTION admin_audit_records_chain();
CREATE TRIGGER append_only BEFORE UPDATE OR DELETE OR TRUNCATE ON admin_audit_records
    FOR EACH STATEMENT EXECUTE FUNCTION admin_audit_records_append_only();
";

// A suspension keeps the status it ends in `suspended_from`, and a lift restores it. Both are
// written as their audit record; these triggers, run as the owner inside the vereniging's scope,
// set the status in the same transaction, so the admin user holds no right on verenigingen and no
// suspension goes unrecorded. A rejected vereniging is not suspended: its rejection shuts it out.
// NOTE: docs/ARCHITECTURE.md 4.1 (#472) and PostgreSQL 18 documentation, CREATE FUNCTION
// ("Writing SECURITY DEFINER Functions Safely": revoke the default EXECUTE from PUBLIC).
const SUSPEND: &str = "
CREATE FUNCTION admin_audit_records_suspend() RETURNS trigger LANGUAGE plpgsql
    SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.vereniging_id', NEW.vereniging_id::text, true);
    UPDATE verenigingen SET status = 'suspended', suspended_from = status
        WHERE id = NEW.vereniging_id AND status IN ('pending', 'active');
    IF NOT FOUND THEN
        RAISE EXCEPTION 'vereniging % is unknown, rejected or already suspended', NEW.vereniging_id
            USING ERRCODE = 'check_violation';
    END IF;
    PERFORM set_config('opencash.vereniging_id', '', true);
    RETURN NULL;
END $$;

CREATE TRIGGER suspend AFTER INSERT ON admin_audit_records
    FOR EACH ROW WHEN (NEW.action = 'vereniging_suspended') EXECUTE FUNCTION admin_audit_records_suspend();

CREATE FUNCTION admin_audit_records_lift() RETURNS trigger LANGUAGE plpgsql
    SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.vereniging_id', NEW.vereniging_id::text, true);
    UPDATE verenigingen SET status = suspended_from, suspended_from = NULL
        WHERE id = NEW.vereniging_id AND status = 'suspended' AND suspended_from IS NOT NULL;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'vereniging % is unknown, not suspended, or has no status from before its suspension',
            NEW.vereniging_id USING ERRCODE = 'check_violation';
    END IF;
    PERFORM set_config('opencash.vereniging_id', '', true);
    RETURN NULL;
END $$;

CREATE TRIGGER lift AFTER INSERT ON admin_audit_records
    FOR EACH ROW WHEN (NEW.action = 'suspension_lifted') EXECUTE FUNCTION admin_audit_records_lift();

REVOKE EXECUTE ON FUNCTION admin_audit_records_suspend() FROM PUBLIC;
REVOKE EXECUTE ON FUNCTION admin_audit_records_lift() FROM PUBLIC;
";

// A reason is free text and may name a person, so it lies in its own row beside its record, outside
// the hash chain, and deleting it leaves the chain whole. The database still refuses a suspension or
// a lift without a reason when the transaction commits.
// NOTE: AVG art. 5 lid 1 onder e and art. 17: personal data is erased when its purpose ends; a
// chained record holds ids only, so erasing never alters a link of the chain.
const REASONS: &str = "
CREATE FUNCTION admin_audit_records_need_a_reason() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF NOT EXISTS (SELECT FROM admin_audit_reasons WHERE record_id = NEW.id) THEN
        RAISE EXCEPTION 'admin audit record % needs a reason', NEW.id USING ERRCODE = 'check_violation';
    END IF;
    RETURN NULL;
END $$;

CREATE CONSTRAINT TRIGGER need_a_reason AFTER INSERT ON admin_audit_records DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW WHEN (NEW.action IN ('vereniging_suspended', 'suspension_lifted', 'question_asked', 'vereniging_rejected', 'logo_rejected', 'kvk_number_rejected'))
    EXECUTE FUNCTION admin_audit_records_need_a_reason();

-- A rejection's reason is one of its fixed codes, and only a rejection has a note (#556).
CREATE FUNCTION admin_audit_reasons_decision() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
DECLARE
    decided text;
BEGIN
    SELECT action INTO decided FROM admin_audit_records WHERE id = NEW.record_id;
    IF decided IS NULL OR decided NOT IN ('vereniging_suspended', 'suspension_lifted', 'question_asked', 'vereniging_rejected', 'logo_rejected', 'kvk_number_rejected') THEN
        RAISE EXCEPTION 'only a suspension, its lift, a question or a rejection carries a reason'
            USING ERRCODE = 'check_violation';
    END IF;
    IF (decided = 'vereniging_rejected')
        <> (NEW.reason IN ('not_a_vereniging', 'not_in_the_netherlands', 'wrong_details', 'no_answer', 'abuse')) THEN
        RAISE EXCEPTION 'a rejection carries one of its fixed reasons' USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.note IS NOT NULL AND decided <> 'vereniging_rejected' THEN
        RAISE EXCEPTION 'only a rejection carries a note' USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;

CREATE TRIGGER decision BEFORE INSERT ON admin_audit_reasons
    FOR EACH ROW EXECUTE FUNCTION admin_audit_reasons_decision();
CREATE TRIGGER no_update BEFORE UPDATE ON admin_audit_reasons
    FOR EACH STATEMENT EXECUTE FUNCTION admin_audit_records_append_only();

-- The admin user reads and appends; only the owner erases, and the app's user sees no row.
ALTER TABLE admin_audit_reasons ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY admin ON admin_audit_reasons FOR ALL TO opencash_admin USING (true) WITH CHECK (true);
CREATE POLICY erase ON admin_audit_reasons FOR DELETE TO opencash_owner USING (true);

-- The exit deletion runs as the owner and erases the reasons of that vereniging's suspensions,
-- lifts, questions and rejection; a DELETE with a WHERE reads the rows it deletes, so the owner
-- sees those reasons and the ids of their records, and no other admin record (decision on #490;
-- PostgreSQL 18 documentation, CREATE POLICY).
CREATE POLICY erase_read ON admin_audit_reasons FOR SELECT TO opencash_owner USING (true);
CREATE POLICY reasons ON admin_audit_records FOR SELECT TO opencash_owner
    USING (action IN ('vereniging_suspended', 'suspension_lifted', 'question_asked', 'vereniging_rejected', 'logo_rejected', 'kvk_number_rejected'));

REVOKE ALL ON admin_audit_reasons FROM opencash;
REVOKE ALL ON SEQUENCE admin_audit_reasons_id_seq FROM opencash;
GRANT SELECT, INSERT (record_id, reason, note) ON admin_audit_reasons TO opencash_admin;
GRANT USAGE ON SEQUENCE admin_audit_reasons_id_seq TO opencash_admin;
";

// The default privileges give the app's user every new table; the admin log is the admin user's
// alone, which reads it and only appends to it.
const GRANTS: &str = "
REVOKE ALL ON admin_audit_records FROM opencash;
REVOKE ALL ON SEQUENCE admin_audit_records_id_seq FROM opencash;
GRANT SELECT, INSERT (actor, role, action, vereniging_id, received_on, logo_id) ON admin_audit_records TO opencash_admin;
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
            // The day the stichting received a bezwaar against a rejection, by mail.
            table.date("received_on").nullable();
            // The logo a decision on a logo is about; no foreign key, as a logo goes with its vereniging.
            table.big_integer("logo_id").nullable();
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
                    "action IN ('signed_in', 'signed_out', 'vereniging_viewed', 'vereniging_suspended', 'suspension_lifted',
                                'hold_started', 'hold_lifted', 'notice_sent', 'key_deleted', 'vereniging_approved',
                                'question_asked', 'vereniging_rejected', 'takeover_approved', 'takeover_refused',
                                'objection_received', 'objection_upheld', 'objection_dismissed', 'logo_approved',
                                'logo_rejected', 'signups_opened', 'signups_closed', 'kvk_number_approved',
                                'kvk_number_rejected')"
                ),
            );
            // NOTE: docs/ARCHITECTURE.md 4.1, 4.3, 4.4 and 4.14: only the bestuur suspends, lifts a
            // suspension, decides on a hold or decides a bezwaar against a rejection.
            table.check(
                "admin_audit_records_decision_check",
                db::raw!(
                    "action NOT IN ('vereniging_suspended', 'suspension_lifted', 'hold_started', 'hold_lifted',
                                    'objection_received', 'objection_upheld', 'objection_dismissed')
                     OR (role = 'bestuur' AND vereniging_id IS NOT NULL)"
                ),
            );
            table.check(
                "admin_audit_records_received_check",
                db::raw!("(action = 'objection_received') = (received_on IS NOT NULL)"),
            );
            // NOTE: verwerkersovereenkomst artikel 12 and 19: the stichting's bestuur informs the
            // verenigingen; the support role sends nothing.
            table.check(
                "admin_audit_records_notice_check",
                db::raw!("action <> 'notice_sent' OR role = 'bestuur'"),
            );
            // NOTE: docs/ARCHITECTURE.md 4.3: support and the bestuur decide on one signup (#556) and
            // on one vereniging's request for a KvK number (#1205).
            table.check(
                "admin_audit_records_review_check",
                db::raw!(
                    "action NOT IN ('vereniging_approved', 'question_asked', 'vereniging_rejected', 'kvk_number_approved',
                                    'kvk_number_rejected') OR vereniging_id IS NOT NULL"
                ),
            );
            // NOTE: decision on #557 (2026-12-18): only the stichting's bestuur lets a new bestuur in.
            table.check(
                "admin_audit_records_takeover_check",
                db::raw!(
                    "action NOT IN ('takeover_approved', 'takeover_refused') OR (role = 'bestuur' AND vereniging_id IS NOT NULL)"
                ),
            );
            table.check(
                "admin_audit_records_logo_check",
                db::raw!("(action IN ('logo_approved', 'logo_rejected')) = (logo_id IS NOT NULL AND vereniging_id IS NOT NULL)"),
            );
            table.check(
                "admin_audit_records_viewed_check",
                db::raw!("action <> 'vereniging_viewed' OR vereniging_id IS NOT NULL"),
            );
        })
        .await?;
    // The schema builder has no triggers, policies or grants.
    tx.query(CHAIN).unprepared().await?;
    tx.query(SUSPEND).unprepared().await?;
    tx.schema()
        .create("admin_audit_reasons", |table| {
            table.id();
            table.foreign_id("record_id").unique().references("admin_audit_records");
            table.text("reason");
            // The note of a rejection beside its fixed reason (#556).
            table.text("note").nullable();
            table.check(
                "admin_audit_reasons_reason_check",
                db::raw!("btrim(reason) <> '' AND char_length(reason) <= 500"),
            );
            table.check(
                "admin_audit_reasons_note_check",
                db::raw!("btrim(note) <> '' AND char_length(note) <= 2000"),
            );
        })
        .await?;
    tx.query(REASONS).unprepared().await?;
    tx.query(GRANTS).unprepared().await?;

    Ok(())
}
