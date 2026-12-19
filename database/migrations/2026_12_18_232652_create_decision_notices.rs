// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// Each decision of the OpenCash team on a vereniging leaves a notice in the vereniging's own rows:
// a suspension and its lift with the reason of the stichting's bestuur, and on a signup the
// approval, a question or the rejection with its fixed reason and note. A trigger copies it from the
// admin's record when the transaction commits, so the admin user holds no right on the vereniging's
// tables. The app shows it in the banner and mails it; the penningmeester answers a question there.
// The same trigger sets the status: an approval makes the vereniging active, and a rejection makes
// it read-only from that day, with the 30 days of the exit before its deletion.
// NOTE: verwerkersovereenkomst artikel 15 lid 8; docs/ARCHITECTURE.md 4.1 and 4.3.
const RULES: &str = "
ALTER TABLE decision_notices ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON decision_notices USING (vereniging_id = current_vereniging());
REVOKE INSERT, UPDATE, DELETE ON decision_notices FROM opencash;
GRANT UPDATE (dispatched, answer, answered_at) ON decision_notices TO opencash;

CREATE POLICY decision_notice ON admin_audit_reasons FOR SELECT TO opencash_owner
    USING (current_setting('opencash.decision_notice', true) = 'on');

CREATE FUNCTION admin_audit_records_decide() RETURNS trigger LANGUAGE plpgsql
    SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    given admin_audit_reasons;
BEGIN
    PERFORM set_config('opencash.decision_notice', 'on', true);
    SELECT * INTO given FROM admin_audit_reasons WHERE record_id = NEW.id;
    PERFORM set_config('opencash.decision_notice', '', true);
    PERFORM set_config('opencash.vereniging_id', NEW.vereniging_id::text, true);
    IF NEW.action IN ('vereniging_approved', 'question_asked', 'vereniging_rejected') THEN
        UPDATE verenigingen SET
            status = CASE NEW.action WHEN 'vereniging_approved' THEN 'active'
                                     WHEN 'vereniging_rejected' THEN 'rejected' ELSE status END,
            leaves_on = CASE NEW.action WHEN 'vereniging_rejected' THEN (now() AT TIME ZONE 'Europe/Amsterdam')::date - 1
                                        ELSE leaves_on END
        WHERE id = NEW.vereniging_id AND status = 'pending';
        IF NOT FOUND THEN
            RAISE EXCEPTION 'vereniging % is unknown or not pending', NEW.vereniging_id
                USING ERRCODE = 'check_violation';
        END IF;
    END IF;
    INSERT INTO decision_notices (vereniging_id, record_id, kind, reason, note)
        VALUES (NEW.vereniging_id, NEW.id,
            CASE NEW.action WHEN 'vereniging_suspended' THEN 'suspended'
                            WHEN 'suspension_lifted' THEN 'suspension_lifted'
                            WHEN 'vereniging_approved' THEN 'approved'
                            WHEN 'question_asked' THEN 'question'
                            ELSE 'rejected' END,
            given.reason, given.note);
    PERFORM set_config('opencash.vereniging_id', '', true);
    RETURN NULL;
END $$;

REVOKE EXECUTE ON FUNCTION admin_audit_records_decide() FROM PUBLIC;
-- Named to fire after need_a_reason, as PostgreSQL fires the triggers of one event by name.
CREATE CONSTRAINT TRIGGER tell AFTER INSERT ON admin_audit_records DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW WHEN (NEW.action IN ('vereniging_suspended', 'suspension_lifted', 'vereniging_approved', 'question_asked', 'vereniging_rejected'))
    EXECUTE FUNCTION admin_audit_records_decide();

-- The review reads each question with its answer, and nothing else of the notices.
CREATE POLICY admin_questions ON decision_notices FOR SELECT TO opencash_owner
    USING (session_user = 'opencash_admin' AND kind = 'question');

CREATE VIEW admin_questions WITH (security_barrier) AS
    SELECT record_id, vereniging_id, created_at, reason AS question, answer, answered_at
    FROM decision_notices WHERE kind = 'question';

GRANT SELECT ON admin_questions TO opencash_admin;

-- The app finds the notices still to send, as ids only.
CREATE POLICY decision_notices_due ON decision_notices FOR SELECT TO opencash_owner
    USING (current_setting('opencash.decision_notices_due', true) = 'on');

CREATE FUNCTION decision_notices_due() RETURNS TABLE (notice_id bigint, vereniging_id bigint)
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.decision_notices_due', 'on', true);
    RETURN QUERY SELECT n.id, n.vereniging_id FROM decision_notices n WHERE NOT n.dispatched ORDER BY n.id;
    PERFORM set_config('opencash.decision_notices_due', '', true);
END $$;

REVOKE ALL ON FUNCTION decision_notices_due() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION decision_notices_due() TO opencash;

-- A rejected vereniging goes 30 days after the decision, its reasons with it; one a preservation
-- order keeps loses the reason and note of its rejection after 12 months all the same.
CREATE FUNCTION erase_rejection_reasons(first_kept timestamptz) RETURNS void
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    IF first_kept IS NULL OR NOT isfinite(first_kept) THEN
        RAISE EXCEPTION 'the moment % is not finite', first_kept USING ERRCODE = 'invalid_parameter_value';
    END IF;
    DELETE FROM admin_audit_reasons WHERE record_id IN
        (SELECT id FROM admin_audit_records WHERE action = 'vereniging_rejected' AND at < first_kept);
END $$;
REVOKE ALL ON FUNCTION erase_rejection_reasons(timestamptz) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION erase_rejection_reasons(timestamptz) TO opencash;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("decision_notices", |table| {
            table.id();
            table.foreign_id("vereniging_id").references("verenigingen");
            table.big_integer("record_id").unique();
            table.text("kind");
            // The reason of a suspension or its lift, the question, or the code of the rejection.
            table.text("reason").nullable();
            table.text("note").nullable();
            table.text("answer").nullable();
            table.timestamp_tz("answered_at").nullable();
            table.boolean("dispatched").default(false);
            table.timestamp_tz("created_at").use_current();
            table.check(
                "decision_notices_kind_check",
                db::raw!("kind IN ('suspended', 'suspension_lifted', 'approved', 'question', 'rejected')"),
            );
            table.check(
                "decision_notices_reason_check",
                db::raw!("(kind = 'approved') = (reason IS NULL) AND (note IS NULL OR kind = 'rejected')"),
            );
            table.check(
                "decision_notices_answer_check",
                db::raw!(
                    "(answer IS NULL) = (answered_at IS NULL) AND (answer IS NULL OR (kind = 'question' AND btrim(answer) <> '' AND char_length(answer) <= 2000))"
                ),
            );
        })
        .await?;
    // The schema builder has no policies, grants, views or triggers.
    tx.query(RULES).unprepared().await.map(drop)
}
