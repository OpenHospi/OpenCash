// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// The daily task finds the verenigingen with a rejected declaratie that still has its receipt or
// IBAN after `first_kept`, leaving out one under a hold; it answers ids alone. Each clearing checks
// the hold again in its own transaction, for its own vereniging only.
// NOTE: docs/ARCHITECTURE.md 4.5 and 4.14 (owner, 2026-12-15): the receipt and IBAN go 12 months
// after the rejection, and nothing of a vereniging goes while a preservation order runs.
const DUE: &str = "
CREATE POLICY declaraties_due ON declaraties FOR SELECT TO opencash_owner
    USING (current_setting('opencash.declaraties_due', true) = 'on');
CREATE FUNCTION verenigingen_with_declaraties_due(first_kept timestamptz) RETURNS SETOF bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    IF first_kept IS NULL OR NOT isfinite(first_kept) THEN
        RAISE EXCEPTION 'the moment % is not finite', first_kept USING ERRCODE = 'invalid_parameter_value';
    END IF;
    PERFORM set_config('opencash.declaraties_due', 'on', true);
    RETURN QUERY SELECT DISTINCT d.vereniging_id FROM declaraties d
        WHERE d.status = 'afgewezen' AND d.decided_at < first_kept
          AND (d.document_id IS NOT NULL OR d.iban IS NOT NULL)
          AND NOT vereniging_held(d.vereniging_id);
    PERFORM set_config('opencash.declaraties_due', '', true);
END $$;
REVOKE EXECUTE ON FUNCTION verenigingen_with_declaraties_due(timestamptz) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION verenigingen_with_declaraties_due(timestamptz) TO opencash;

CREATE FUNCTION current_vereniging_held() RETURNS boolean
    LANGUAGE sql STABLE SECURITY DEFINER SET search_path = public, pg_temp
    RETURN vereniging_held(current_vereniging());
REVOKE EXECUTE ON FUNCTION current_vereniging_held() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION current_vereniging_held() TO opencash;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(DUE).unprepared().await?;

    Ok(())
}
