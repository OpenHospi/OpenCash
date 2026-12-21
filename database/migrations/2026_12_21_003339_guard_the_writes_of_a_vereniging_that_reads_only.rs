// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// A vereniging past its end date or its vereffening, or suspended, takes no new entry, declaratie,
// document or MCP write, whichever path writes it; `VerenigingId::read_only` is the same rule in
// the app. A rejection sets the end date to yesterday, so a rejected vereniging is refused too. The
// guard asks for an open row it can see, so a write whose vereniging row-level security hides is
// refused as well.
// NOTE: verwerkersovereenkomst art. 15 lid 4 and lid 8, art. 17 lid 3; ASVS 5.0 8.3.2.
const GUARD: &str = "
CREATE FUNCTION vereniging_reads_only() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF NOT EXISTS (SELECT FROM verenigingen v WHERE v.id = NEW.vereniging_id
                   AND v.status <> 'suspended'
                   AND coalesce(least(v.leaves_on, v.liquidation_ended_on)
                                >= (now() AT TIME ZONE 'Europe/Amsterdam')::date, true)) THEN
        RAISE EXCEPTION 'vereniging % reads only', NEW.vereniging_id
            USING ERRCODE = 'check_violation', CONSTRAINT = 'vereniging_reads_only';
    END IF;
    RETURN NEW;
END $$;

CREATE TRIGGER reads_only BEFORE INSERT ON journal_entries
    FOR EACH ROW EXECUTE FUNCTION vereniging_reads_only();
CREATE TRIGGER reads_only BEFORE INSERT ON declaraties
    FOR EACH ROW EXECUTE FUNCTION vereniging_reads_only();
CREATE TRIGGER reads_only BEFORE INSERT ON documents
    FOR EACH ROW EXECUTE FUNCTION vereniging_reads_only();
CREATE TRIGGER reads_only BEFORE INSERT ON mcp_writes
    FOR EACH ROW EXECUTE FUNCTION vereniging_reads_only();
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(GUARD).unprepared().await?;

    Ok(())
}
