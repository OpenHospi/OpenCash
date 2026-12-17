// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// A suspension keeps the status it ends in `suspended_from`; a lift is written as its audit record,
// and this trigger, run as the owner inside the vereniging's scope, restores that status in the same
// transaction, so the admin user still holds no right on verenigingen.
// NOTE: docs/ARCHITECTURE.md 4.1 (#472): a lift returns the vereniging to its status from before
// the suspension. A row suspended before this migration has no such status and cannot be lifted.
const LIFT: &str = "
CREATE OR REPLACE FUNCTION admin_audit_records_suspend() RETURNS trigger LANGUAGE plpgsql
    SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.vereniging_id', NEW.vereniging_id::text, true);
    UPDATE verenigingen SET status = 'suspended', suspended_from = status
        WHERE id = NEW.vereniging_id AND status <> 'suspended';
    IF NOT FOUND THEN
        RAISE EXCEPTION 'vereniging % is unknown or already suspended', NEW.vereniging_id
            USING ERRCODE = 'check_violation';
    END IF;
    PERFORM set_config('opencash.vereniging_id', '', true);
    RETURN NULL;
END $$;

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

GRANT INSERT (reason) ON admin_audit_records TO opencash_admin;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("verenigingen", |table| {
            table.text("suspended_from").nullable();
            table.check(
                "verenigingen_suspended_from_check",
                db::raw!("suspended_from IS NULL OR (status = 'suspended' AND suspended_from IN ('pending', 'active', 'rejected'))"),
            );
        })
        .await?;
    tx.schema()
        .alter("admin_audit_records", |table| {
            table.text("reason").nullable();
            table.drop_check("admin_audit_records_action_check");
            table.drop_check("admin_audit_records_decision_check");
            table.check(
                "admin_audit_records_action_check",
                db::raw!(
                    "action IN ('signed_in', 'signed_out', 'vereniging_viewed', 'vereniging_suspended', 'suspension_lifted', 'deletion_started')"
                ),
            );
            // NOTE: docs/ARCHITECTURE.md 4.1 and 4.4: only the bestuur suspends, lifts a suspension
            // or starts a deletion.
            table.check(
                "admin_audit_records_decision_check",
                db::raw!(
                    "action NOT IN ('vereniging_suspended', 'suspension_lifted', 'deletion_started') OR (role = 'bestuur' AND vereniging_id IS NOT NULL)"
                ),
            );
            table.check(
                "admin_audit_records_reason_check",
                db::raw!(
                    "(action = 'suspension_lifted') = (reason IS NOT NULL AND btrim(reason) <> '' AND char_length(reason) <= 500)"
                ),
            );
        })
        .await?;
    // The schema builder has no triggers or column grants.
    tx.query(LIFT).unprepared().await?;

    Ok(())
}
