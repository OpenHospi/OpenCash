// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// The closed file of a switch holds the boekjaar before the first one in OpenCash, so it goes on
// its own date, before that first boekjaar: 7 years after its end, then the export year. Its
// accounts and codes go with it once no line of the current file uses them; the switch and the
// current file go with the first boekjaar (erase_boekjaar).
// NOTE: BW 2:10 lid 3 and AWR art. 52 lid 4 (7 years); docs/ARCHITECTURE.md 4.11 (the export year).
const ERASE: &str = "
ALTER TABLE retention_notices DROP CONSTRAINT retention_notices_once;
ALTER TABLE retention_notices ADD CONSTRAINT retention_notices_once
    UNIQUE NULLS NOT DISTINCT (vereniging_id, boekjaar_id, journal_entry_id, xaf_file_id, notice);
ALTER TABLE retention_notices ADD CONSTRAINT retention_notices_subject_check
    CHECK (journal_entry_id IS NULL OR xaf_file_id IS NULL);

CREATE POLICY retention ON xaf_files FOR SELECT TO opencash_owner
    USING (current_setting('opencash.retention_due', true) = 'on');

CREATE FUNCTION erase_xaf_file(closed bigint, today date) RETURNS text
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    v bigint := current_vereniging();
    f xaf_files;
BEGIN
    IF today IS NULL OR NOT isfinite(today) THEN
        RAISE EXCEPTION 'the day % is no finite date', today USING ERRCODE = 'invalid_parameter_value';
    END IF;
    SELECT * INTO f FROM xaf_files x WHERE x.vereniging_id = v AND x.id = closed AND x.kind = 'afgesloten' FOR UPDATE;
    IF NOT FOUND THEN
        RETURN 'erased_before';
    ELSIF today <= (f.ends_on + interval '8 years')::date THEN
        RETURN 'not_due';
    ELSIF vereniging_held(v) THEN
        RETURN 'held';
    END IF;

    PERFORM set_config('opencash.retention_erase', 'on', true);
    DELETE FROM xaf_lines x WHERE x.vereniging_id = v AND x.xaf_file_id = f.id;
    DELETE FROM xaf_files x WHERE x.vereniging_id = v AND x.id = f.id;
    DELETE FROM xaf_accounts a
     WHERE a.vereniging_id = v AND a.xaf_switch_id = f.xaf_switch_id
       AND NOT EXISTS (SELECT FROM xaf_lines x WHERE x.vereniging_id = v AND x.xaf_account_id = a.id);
    DELETE FROM xaf_codes c
     WHERE c.vereniging_id = v AND c.xaf_switch_id = f.xaf_switch_id
       AND NOT EXISTS (SELECT FROM xaf_lines x
                        WHERE x.vereniging_id = v AND c.id IN (x.cost_id, x.project_id, x.vat_id));
    PERFORM set_config('opencash.retention_erase', '', true);

    RETURN 'erased';
END $$;
REVOKE EXECUTE ON FUNCTION erase_xaf_file(bigint, date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION erase_xaf_file(bigint, date) TO opencash;

-- The scheduled run also visits a vereniging whose closed file nears its date.
CREATE OR REPLACE FUNCTION verenigingen_with_retention_due(today date) RETURNS SETOF bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    IF today IS NULL OR NOT isfinite(today) THEN
        RAISE EXCEPTION 'the day % is no finite date', today USING ERRCODE = 'invalid_parameter_value';
    END IF;
    PERFORM set_config('opencash.retention_due', 'on', true);
    RETURN QUERY SELECT b.vereniging_id FROM boekjaren b
        WHERE b.erased_on IS NULL AND (b.ends_on + interval '8 years' - interval '3 months')::date <= today
        UNION
        SELECT k.vereniging_id FROM kept_entries k
        UNION
        SELECT f.vereniging_id FROM xaf_files f
         WHERE f.kind = 'afgesloten' AND (f.ends_on + interval '8 years' - interval '3 months')::date <= today;
    PERFORM set_config('opencash.retention_due', '', true);
END $$;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // A notice about the closed file of a switch names it, under the boekjaar that file opens.
    tx.schema()
        .alter("retention_notices", |table| {
            table.foreign_id("xaf_file_id").nullable();
            table
                .foreign(["vereniging_id", "xaf_file_id"])
                .references("xaf_files", ["vereniging_id", "id"])
                .cascade_on_delete();
        })
        .await?;
    tx.query(ERASE).unprepared().await?;

    Ok(())
}
