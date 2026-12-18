// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// The scheduled expiry finds the verenigingen with an open proposal proposed before a moment, then
// expires each one inside that vereniging's own scope. The function runs as its owner, whose policy
// shows every proposal only while the function's own setting is on, and returns ids alone.
// NOTE: PostgreSQL 18 documentation, CREATE FUNCTION (SECURITY DEFINER) and 5.9 "Row Security
// Policies" (a policy applies only to the roles it names).
const EXPIRY: &str = "
CREATE POLICY expiry ON passkey_resets FOR SELECT TO opencash_owner
    USING (current_setting('opencash.passkey_reset_expiry', true) = 'on');

CREATE FUNCTION verenigingen_with_open_passkey_resets(proposed_before timestamptz) RETURNS SETOF bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.passkey_reset_expiry', 'on', true);
    RETURN QUERY SELECT DISTINCT vereniging_id FROM passkey_resets
        WHERE confirmed_at IS NULL AND withdrawn_at IS NULL AND expired_at IS NULL
            AND proposed_at < proposed_before;
    PERFORM set_config('opencash.passkey_reset_expiry', '', true);
END $$;

REVOKE ALL ON FUNCTION verenigingen_with_open_passkey_resets(timestamptz) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION verenigingen_with_open_passkey_resets(timestamptz) TO opencash;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(EXPIRY).unprepared().await?;

    Ok(())
}
