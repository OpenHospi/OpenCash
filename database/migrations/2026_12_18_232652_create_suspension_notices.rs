// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// A suspension and its lift each leave a notice in the vereniging's own rows, with the reason the
// stichting's bestuur gave: the trigger copies it from the admin reason in the same transaction, so
// the admin user still holds no right on the vereniging's tables. The app shows the reason in the
// banner and mails it to the bestuur, the penningmeester and the role address.
// NOTE: verwerkersovereenkomst artikel 15 lid 8; docs/ARCHITECTURE.md 4.1.
const RULES: &str = "
ALTER TABLE suspension_notices ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON suspension_notices USING (vereniging_id = current_vereniging());
REVOKE INSERT, UPDATE, DELETE ON suspension_notices FROM opencash;
GRANT UPDATE (dispatched) ON suspension_notices TO opencash;

CREATE POLICY suspension_notices ON admin_audit_records FOR SELECT TO opencash_owner
    USING (current_setting('opencash.suspension_notice', true) = 'on');

CREATE FUNCTION admin_audit_reasons_tell() RETURNS trigger LANGUAGE plpgsql
    SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    decided admin_audit_records;
BEGIN
    PERFORM set_config('opencash.suspension_notice', 'on', true);
    SELECT * INTO decided FROM admin_audit_records WHERE id = NEW.record_id;
    PERFORM set_config('opencash.suspension_notice', '', true);
    IF decided.action IN ('vereniging_suspended', 'suspension_lifted') THEN
        PERFORM set_config('opencash.vereniging_id', decided.vereniging_id::text, true);
        INSERT INTO suspension_notices (vereniging_id, record_id, lifted, reason)
            VALUES (decided.vereniging_id, decided.id, decided.action = 'suspension_lifted', NEW.reason);
        PERFORM set_config('opencash.vereniging_id', '', true);
    END IF;
    RETURN NULL;
END $$;

REVOKE EXECUTE ON FUNCTION admin_audit_reasons_tell() FROM PUBLIC;
CREATE TRIGGER tell AFTER INSERT ON admin_audit_reasons FOR EACH ROW EXECUTE FUNCTION admin_audit_reasons_tell();

-- The app finds the notices still to send, as ids only.
CREATE POLICY suspension_notices_due ON suspension_notices FOR SELECT TO opencash_owner
    USING (current_setting('opencash.suspension_notices_due', true) = 'on');

CREATE FUNCTION suspension_notices_due() RETURNS TABLE (notice_id bigint, vereniging_id bigint)
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.suspension_notices_due', 'on', true);
    RETURN QUERY SELECT n.id, n.vereniging_id FROM suspension_notices n WHERE NOT n.dispatched ORDER BY n.id;
    PERFORM set_config('opencash.suspension_notices_due', '', true);
END $$;

REVOKE ALL ON FUNCTION suspension_notices_due() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION suspension_notices_due() TO opencash;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("suspension_notices", |table| {
            table.id();
            table.foreign_id("vereniging_id").references("verenigingen");
            table.big_integer("record_id").unique();
            table.boolean("lifted");
            table.text("reason");
            table.boolean("dispatched").default(false);
            table.timestamp_tz("created_at").use_current();
        })
        .await?;
    // The schema builder has no policies, grants or triggers.
    tx.query(RULES).unprepared().await.map(drop)
}
