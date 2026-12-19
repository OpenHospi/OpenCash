// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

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
    FOR EACH ROW WHEN (NEW.action IN ('vereniging_suspended', 'suspension_lifted', 'question_asked', 'vereniging_rejected'))
    EXECUTE FUNCTION admin_audit_records_need_a_reason();

-- A rejection's reason is one of its fixed codes, and only a rejection has a note (#556).
CREATE FUNCTION admin_audit_reasons_decision() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
DECLARE
    decided text;
BEGIN
    SELECT action INTO decided FROM admin_audit_records WHERE id = NEW.record_id;
    IF decided IS NULL OR decided NOT IN ('vereniging_suspended', 'suspension_lifted', 'question_asked', 'vereniging_rejected') THEN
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

REVOKE ALL ON admin_audit_reasons FROM opencash;
REVOKE ALL ON SEQUENCE admin_audit_reasons_id_seq FROM opencash;
GRANT SELECT, INSERT (record_id, reason, note) ON admin_audit_reasons TO opencash_admin;
GRANT USAGE ON SEQUENCE admin_audit_reasons_id_seq TO opencash_admin;
";

// A rejected vereniging is not suspended: its rejection already shuts it out.
const SUSPEND: &str = "
CREATE OR REPLACE FUNCTION admin_audit_records_suspend() RETURNS trigger LANGUAGE plpgsql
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
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // No release ran the lift migration, so no chained record holds a reason to move.
    tx.schema()
        .alter("admin_audit_records", |table| {
            table.drop_check("admin_audit_records_reason_check");
            table.drop_column("reason");
        })
        .await?;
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
    // The schema builder has no triggers, policies or grants.
    tx.query(REASONS).unprepared().await?;
    tx.query(SUSPEND).unprepared().await?;

    Ok(())
}
