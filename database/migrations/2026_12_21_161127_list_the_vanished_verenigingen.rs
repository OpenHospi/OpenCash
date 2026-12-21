// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// A vereniging leaves only through the exit or rejection deletion, whose key_deleted record stays in
// the admin chain; an anchored one gone without it lost its rows some other way. The anchored ids
// arrive as a JSON array.
// NOTE: PostgreSQL 18 documentation, CREATE FUNCTION, "Writing SECURITY DEFINER Functions Safely".
const VANISHED: &str = "
CREATE FUNCTION vanished_verenigingen(anchored jsonb) RETURNS SETOF bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.audit_anchors', 'on', true);
    RETURN QUERY SELECT a.id::bigint FROM jsonb_array_elements_text(anchored) AS a(id)
        WHERE NOT EXISTS (SELECT FROM verenigingen v WHERE v.id = a.id::bigint)
          AND NOT EXISTS (SELECT FROM admin_audit_records r
                          WHERE r.action = 'key_deleted' AND r.vereniging_id = a.id::bigint)
        ORDER BY 1;
    PERFORM set_config('opencash.audit_anchors', '', true);
END $$;

REVOKE ALL ON FUNCTION vanished_verenigingen(jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION vanished_verenigingen(jsonb) TO opencash;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The schema builder has no function or grant.
    tx.query(VANISHED).unprepared().await?;

    Ok(())
}
