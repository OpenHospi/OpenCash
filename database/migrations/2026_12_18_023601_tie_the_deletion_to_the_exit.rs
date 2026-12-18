// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// The stichting's bestuur may start the deletion only of a vereniging on its way out: one that set
// its end date, whose vereffening ended, or that was rejected. The trigger runs as the owner, whose
// `admin_metadata` policy shows the row to the admin user's connection; the view tells the admin
// page the same, so it offers the button only then.
// NOTE: OWASP ASVS 5.0 2.3.1 (business logic in its order) and docs/ARCHITECTURE.md 4.11.
const EXIT: &str = "
CREATE FUNCTION admin_audit_records_deletion_started() RETURNS trigger LANGUAGE plpgsql
    SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    IF NOT EXISTS (
        SELECT FROM verenigingen WHERE id = NEW.vereniging_id
            AND (leaves_on IS NOT NULL OR liquidation_ended_on IS NOT NULL
                 OR status = 'rejected' OR suspended_from = 'rejected')
    ) THEN
        RAISE EXCEPTION 'vereniging % is unknown or not leaving OpenCash', NEW.vereniging_id
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;

CREATE TRIGGER deletion_started BEFORE INSERT ON admin_audit_records
    FOR EACH ROW WHEN (NEW.action = 'deletion_started')
    EXECUTE FUNCTION admin_audit_records_deletion_started();

CREATE OR REPLACE VIEW admin_verenigingen WITH (security_barrier) AS
    SELECT v.id, v.name, v.slug, v.status,
        (SELECT count(*) FROM users u WHERE u.vereniging_id = v.id) AS users,
        (SELECT count(*) FROM journal_entries e WHERE e.vereniging_id = v.id) AS journal_entries,
        (SELECT count(*) FROM documents d WHERE d.vereniging_id = v.id) AS documents,
        (v.leaves_on IS NOT NULL OR v.liquidation_ended_on IS NOT NULL
            OR v.status = 'rejected' OR v.suspended_from IS NOT DISTINCT FROM 'rejected') AS leaving
    FROM verenigingen v;
";

// A definer function runs with its owner's rights, so nobody calls one but the user it is granted
// to; a trigger fires its function whatever the inserting user may execute.
// NOTE: PostgreSQL 18 documentation, CREATE FUNCTION (\"Writing SECURITY DEFINER Functions
// Safely\": revoke the default EXECUTE from PUBLIC) and CREATE TRIGGER (the EXECUTE right is
// checked when the trigger is created, not when it fires); OWASP ASVS 5.0 8.4.1.
const EXECUTE: &str = "
REVOKE EXECUTE ON FUNCTION admin_audit_records_suspend() FROM PUBLIC;
REVOKE EXECUTE ON FUNCTION admin_audit_records_lift() FROM PUBLIC;
REVOKE EXECUTE ON FUNCTION admin_audit_records_deletion_started() FROM PUBLIC;
REVOKE EXECUTE ON FUNCTION audit_records_chain() FROM PUBLIC;
";

// The expiry asks for proposals older than a moment; an infinite or missing one is a bug in the
// caller, refused loudly instead of answering every open proposal. The app's clock is injected
// (tests travel), so the database does not compare the moment with its own now().
const EXPIRY: &str = "
CREATE OR REPLACE FUNCTION verenigingen_with_open_passkey_resets(proposed_before timestamptz) RETURNS SETOF bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    IF proposed_before IS NULL OR NOT isfinite(proposed_before) THEN
        RAISE EXCEPTION 'the cutoff % is no finite moment', proposed_before
            USING ERRCODE = 'invalid_parameter_value';
    END IF;
    PERFORM set_config('opencash.passkey_reset_expiry', 'on', true);
    RETURN QUERY SELECT DISTINCT vereniging_id FROM passkey_resets
        WHERE confirmed_at IS NULL AND withdrawn_at IS NULL AND expired_at IS NULL
            AND proposed_at < proposed_before;
    PERFORM set_config('opencash.passkey_reset_expiry', '', true);
END $$;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The schema builder has no triggers, views or function rights.
    tx.query(EXIT).unprepared().await?;
    tx.query(EXECUTE).unprepared().await?;
    tx.query(EXPIRY).unprepared().await?;

    Ok(())
}
