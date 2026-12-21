// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// The hourly anchors run lists the verenigingen and reads the admin chain as the admin's user, so no
// tenant request, which runs as opencash, can call these functions (#1435). An anchored vereniging
// that is gone comes with whether the admin chain records its key's deletion; the run then also asks
// OpenBao whether the key is gone (src/audit_anchors.rs).
// NOTE: OWASP ASVS 5.0 13.2.2 and 16.4.2; PostgreSQL 18 documentation, CREATE FUNCTION, "Writing
// SECURITY DEFINER Functions Safely".
const ADMIN_ONLY: &str = "
DROP FUNCTION IF EXISTS vanished_verenigingen(jsonb);

CREATE FUNCTION departed_verenigingen(anchored jsonb) RETURNS TABLE (id bigint, key_deleted boolean)
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.audit_anchors', 'on', true);
    RETURN QUERY SELECT a.id::bigint, EXISTS (SELECT FROM admin_audit_records r
                                             WHERE r.action = 'key_deleted' AND r.vereniging_id = a.id::bigint)
        FROM jsonb_array_elements_text(anchored) AS a(id)
        WHERE NOT EXISTS (SELECT FROM verenigingen v WHERE v.id = a.id::bigint)
        ORDER BY 1;
    PERFORM set_config('opencash.audit_anchors', '', true);
END $$;

REVOKE ALL ON FUNCTION departed_verenigingen(jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION departed_verenigingen(jsonb) TO opencash_admin;
REVOKE EXECUTE ON FUNCTION admin_audit_chain_check(jsonb) FROM opencash;
GRANT EXECUTE ON FUNCTION admin_audit_chain_check(jsonb) TO opencash_admin;
REVOKE EXECUTE ON FUNCTION audited_verenigingen() FROM opencash;
GRANT EXECUTE ON FUNCTION audited_verenigingen() TO opencash_admin;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The schema builder has no function or grant.
    tx.query(ADMIN_ONLY).unprepared().await?;

    Ok(())
}
