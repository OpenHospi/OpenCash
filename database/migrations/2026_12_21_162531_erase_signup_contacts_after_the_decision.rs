// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// The applicant's contact goes 30 days after the last decision on the signup, an approval, a
// rejection or an upheld bezwaar (owner, 2026-12-21, #1439). The app's user holds no right on the
// table and reads no admin record, so the erase runs as the owner, whose policies show the decisions
// and the contacts only while the function's own setting is on; it answers a count alone.
// NOTE: AVG art. 5 lid 1 onder c and e; docs/legal/privacyverklaring.md 1.2; PostgreSQL 18
// documentation, CREATE POLICY (a DELETE with a WHERE also applies the SELECT policies).
const ERASE: &str = "
CREATE POLICY signup_contacts_erase ON admin_audit_records FOR SELECT TO opencash_owner
    USING (current_setting('opencash.signup_contacts_erase', true) = 'on'
           AND action IN ('vereniging_approved', 'vereniging_rejected', 'objection_upheld'));
CREATE POLICY erase_read ON signup_contacts FOR SELECT TO opencash_owner
    USING (current_setting('opencash.signup_contacts_erase', true) = 'on');
CREATE POLICY erase ON signup_contacts FOR DELETE TO opencash_owner
    USING (current_setting('opencash.signup_contacts_erase', true) = 'on');

CREATE FUNCTION erase_signup_contacts(first_kept timestamptz) RETURNS bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    erased bigint;
BEGIN
    IF first_kept IS NULL OR NOT isfinite(first_kept) THEN
        RAISE EXCEPTION 'the moment % is not finite', first_kept USING ERRCODE = 'invalid_parameter_value';
    END IF;
    PERFORM set_config('opencash.signup_contacts_erase', 'on', true);
    DELETE FROM signup_contacts c
     WHERE (SELECT max(r.at) FROM admin_audit_records r
             WHERE r.vereniging_id = c.vereniging_id
               AND r.action IN ('vereniging_approved', 'vereniging_rejected', 'objection_upheld')) < first_kept;
    GET DIAGNOSTICS erased = ROW_COUNT;
    PERFORM set_config('opencash.signup_contacts_erase', '', true);
    RETURN erased;
END $$;

REVOKE ALL ON FUNCTION erase_signup_contacts(timestamptz) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION erase_signup_contacts(timestamptz) TO opencash;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The schema builder has no policies or functions.
    tx.query(ERASE).unprepared().await.map(drop)
}
