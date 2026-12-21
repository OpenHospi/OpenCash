// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// Each check walks a chain and compares it with the anchors OpenBao keeps of it (src/audit_anchors.rs):
// it answers the count, the head, and the first seq whose link or anchor does not hold. A missing
// anchored record counts as broken, so a removed tail shows. Anchors arrive as JSON objects of seq
// and hex hash.
// NOTE: OWASP ASVS 5.0 16.4.2 and 16.4.3; LEAST ignores nulls (PostgreSQL 18 documentation, 9.18.4).
const CHECKS: &str = "
CREATE FUNCTION audit_chain_check(anchors jsonb)
    RETURNS TABLE (records bigint, head_seq bigint, head_hash text, broken bigint)
    LANGUAGE sql STABLE SET search_path = public, pg_temp
BEGIN ATOMIC
    WITH links AS (
        SELECT seq, hash, hash IS DISTINCT FROM audit_hash(lag(hash) OVER w, a)
                          OR seq - lag(seq, 1, 0::bigint) OVER w <> 1 AS bad
        FROM audit_records a WINDOW w AS (ORDER BY seq)
    )
    SELECT count(*), max(seq), (SELECT encode(hash, 'hex') FROM links ORDER BY seq DESC LIMIT 1),
        least(min(seq) FILTER (WHERE bad),
              (SELECT min(x.seq) FROM jsonb_to_recordset(anchors) AS x(seq bigint, hash text)
               LEFT JOIN links l ON l.seq = x.seq WHERE encode(l.hash, 'hex') IS DISTINCT FROM x.hash))
    FROM links;
END;

-- The app's user reads no admin record and lists no vereniging; these run as the owner, whose
-- policies show the rows only while the flag is on, and answer seqs and hashes only.
CREATE POLICY audit_anchors ON admin_audit_records FOR SELECT TO opencash_owner
    USING (current_setting('opencash.audit_anchors', true) = 'on');
CREATE POLICY audit_anchors ON verenigingen FOR SELECT TO opencash_owner
    USING (current_setting('opencash.audit_anchors', true) = 'on');

CREATE FUNCTION admin_audit_chain_check(anchors jsonb)
    RETURNS TABLE (records bigint, head_seq bigint, head_hash text, broken bigint)
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.audit_anchors', 'on', true);
    RETURN QUERY WITH links AS (
        SELECT r.seq, r.hash, r.hash IS DISTINCT FROM admin_audit_hash(lag(r.hash) OVER w, r)
                              OR r.seq - lag(r.seq, 1, 0::bigint) OVER w <> 1 AS bad
        FROM admin_audit_records r WINDOW w AS (ORDER BY r.seq)
    )
    SELECT count(*), max(links.seq), (SELECT encode(l.hash, 'hex') FROM links l ORDER BY l.seq DESC LIMIT 1),
        least(min(links.seq) FILTER (WHERE links.bad),
              (SELECT min(x.seq) FROM jsonb_to_recordset(anchors) AS x(seq bigint, hash text)
               LEFT JOIN links l ON l.seq = x.seq WHERE encode(l.hash, 'hex') IS DISTINCT FROM x.hash))
    FROM links;
    PERFORM set_config('opencash.audit_anchors', '', true);
END $$;

CREATE FUNCTION audited_verenigingen() RETURNS SETOF bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.audit_anchors', 'on', true);
    RETURN QUERY SELECT id FROM verenigingen ORDER BY id;
    PERFORM set_config('opencash.audit_anchors', '', true);
END $$;

-- A vereniging leaves only through the exit or rejection deletion, whose key_deleted record stays in
-- the admin chain; an anchored one gone without it lost its rows some other way. The anchored ids
-- arrive as a JSON array.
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

-- NOTE: PostgreSQL 18 documentation, CREATE FUNCTION, \"Writing SECURITY DEFINER Functions Safely\".
REVOKE ALL ON FUNCTION admin_audit_chain_check(jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION admin_audit_chain_check(jsonb) TO opencash;
REVOKE ALL ON FUNCTION audited_verenigingen() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION audited_verenigingen() TO opencash;
REVOKE ALL ON FUNCTION vanished_verenigingen(jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION vanished_verenigingen(jsonb) TO opencash;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The schema builder has no function or row-level security policy.
    tx.query(CHECKS).unprepared().await?;

    Ok(())
}
