// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The bestuur of the stichting writes a notice in the admin area: an admin audit record with ids
// only, and beside it the subject and text, which the app reads to send them. The admin never sees
// an address: the app sends each notice inside the vereniging's own scope, where it decrypts the
// role address, and keeps one row per recipient, so a retry sends nothing twice.
// NOTE: verwerkersovereenkomst artikel 10, 12, 13, 18 and 19; docs/ARCHITECTURE.md 4.1 and 4.13.
const RULES: &str = "
CREATE FUNCTION admin_audit_records_need_a_notice() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF NOT EXISTS (SELECT FROM admin_notices WHERE record_id = NEW.id) THEN
        RAISE EXCEPTION 'admin audit record % needs its notice', NEW.id USING ERRCODE = 'check_violation';
    END IF;
    RETURN NULL;
END $$;

CREATE CONSTRAINT TRIGGER need_a_notice AFTER INSERT ON admin_audit_records DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW WHEN (NEW.action = 'notice_sent')
    EXECUTE FUNCTION admin_audit_records_need_a_notice();

CREATE FUNCTION admin_notices_sent() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF NOT EXISTS (SELECT FROM admin_audit_records WHERE id = NEW.record_id AND action = 'notice_sent') THEN
        RAISE EXCEPTION 'a notice belongs to a notice_sent record' USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;

CREATE TRIGGER sent BEFORE INSERT ON admin_notices FOR EACH ROW EXECUTE FUNCTION admin_notices_sent();
CREATE TRIGGER no_update BEFORE UPDATE ON admin_notices
    FOR EACH STATEMENT EXECUTE FUNCTION admin_audit_records_append_only();

-- The admin user writes and reads notices; the app's user reads them to send them.
ALTER TABLE admin_notices ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY admin ON admin_notices FOR ALL TO opencash_admin USING (true) WITH CHECK (true);
CREATE POLICY app ON admin_notices FOR SELECT TO opencash USING (true);
REVOKE ALL ON admin_notices FROM opencash;
GRANT SELECT (id, subject, body) ON admin_notices TO opencash;
GRANT SELECT, INSERT (record_id, subject, body) ON admin_notices TO opencash_admin;
GRANT USAGE ON SEQUENCE admin_notices_id_seq TO opencash_admin;

ALTER TABLE notice_mailings ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON notice_mailings USING (vereniging_id = current_vereniging());
REVOKE UPDATE ON notice_mailings FROM opencash;

ALTER TABLE notice_deliveries ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON notice_deliveries USING (vereniging_id = current_vereniging());
REVOKE UPDATE ON notice_deliveries FROM opencash;
CREATE UNIQUE INDEX notice_deliveries_once ON notice_deliveries (notice_id, vereniging_id, coalesce(user_id, 0));

-- The app finds the notices still to send, each with its vereniging, as ids only: one vereniging,
-- or every vereniging that exists when the notice names none.
CREATE POLICY notices_due ON verenigingen FOR SELECT TO opencash_owner
    USING (current_setting('opencash.notices_due', true) = 'on');
CREATE POLICY notices_due ON admin_audit_records FOR SELECT TO opencash_owner
    USING (current_setting('opencash.notices_due', true) = 'on');
CREATE POLICY notices_due ON notice_mailings FOR SELECT TO opencash_owner
    USING (current_setting('opencash.notices_due', true) = 'on');

CREATE FUNCTION admin_notices_due() RETURNS TABLE (notice_id bigint, vereniging_id bigint)
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.notices_due', 'on', true);
    RETURN QUERY SELECT n.id, v.id
        FROM admin_notices n
        JOIN admin_audit_records r ON r.id = n.record_id
        JOIN verenigingen v ON r.vereniging_id IS NULL OR v.id = r.vereniging_id
        WHERE NOT EXISTS (SELECT FROM notice_mailings m WHERE m.notice_id = n.id AND m.vereniging_id = v.id)
        ORDER BY n.id, v.id;
    PERFORM set_config('opencash.notices_due', '', true);
END $$;

REVOKE ALL ON FUNCTION admin_notices_due() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION admin_notices_due() TO opencash;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("admin_audit_records", |table| {
            table.drop_check("admin_audit_records_action_check");
            table.check(
                "admin_audit_records_action_check",
                db::raw!(
                    "action IN ('signed_in', 'signed_out', 'vereniging_viewed', 'vereniging_suspended', 'suspension_lifted',
                                'deletion_started', 'hold_started', 'hold_lifted', 'notice_sent', 'vereniging_approved',
                                'question_asked', 'vereniging_rejected')"
                ),
            );
            // NOTE: verwerkersovereenkomst artikel 12 and 19: the stichting's bestuur informs the
            // verenigingen; the support role sends nothing.
            table.check(
                "admin_audit_records_notice_check",
                db::raw!("action <> 'notice_sent' OR role = 'bestuur'"),
            );
            // NOTE: docs/ARCHITECTURE.md 4.3: support and the bestuur decide on one signup (#556).
            table.check(
                "admin_audit_records_review_check",
                db::raw!(
                    "action NOT IN ('vereniging_approved', 'question_asked', 'vereniging_rejected') OR vereniging_id IS NOT NULL"
                ),
            );
        })
        .await?;
    tx.schema()
        .create("admin_notices", |table| {
            table.id();
            table.foreign_id("record_id").unique().references("admin_audit_records");
            table.text("subject");
            table.text("body");
            table.check(
                "admin_notices_subject_check",
                db::raw!("btrim(subject) <> '' AND char_length(subject) <= 150"),
            );
            table.check(
                "admin_notices_body_check",
                db::raw!("btrim(body) <> '' AND char_length(body) <= 5000"),
            );
        })
        .await?;
    tx.schema()
        .create("notice_mailings", |table| {
            table.id();
            table.foreign_id("notice_id").references("admin_notices");
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.timestamp_tz("created_at").use_current();
            table.unique(["notice_id", "vereniging_id"]);
        })
        .await?;
    tx.schema()
        .create("notice_deliveries", |table| {
            table.id();
            table.foreign_id("notice_id").references("admin_notices");
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            // No user: the vereniging's role address.
            table.foreign_id("user_id").nullable().references("users");
            table.timestamp_tz("sent_at").use_current();
        })
        .await?;
    // The schema builder has no triggers, policies, grants or expression indexes.
    tx.query(RULES).unprepared().await.map(drop)
}
