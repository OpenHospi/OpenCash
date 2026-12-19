// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: docs/ARCHITECTURE.md 4.7 and 4.12 (owner, 2026-12-14): a btw tijdvak the penningmeester
// marked as aangegeven takes no new journal line with a btw-code, and no btw status starts inside
// it; a later correction goes into the next aangifte or a suppletie (AWR art. 10a lid 1, #79).
// A posted entry never changes its date, so a check on insert suffices.
const RULES: &str = "
CREATE FUNCTION btw_aangifte_tijdvak() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF NOT EXISTS (SELECT FROM btw_tijdvakken(NEW.starts_on, NEW.starts_on) t
                    WHERE lower(t) = NEW.starts_on AND upper(t) = NEW.ends_on + 1) THEN
        RAISE EXCEPTION '% to % is no btw tijdvak of the vereniging', NEW.starts_on, NEW.ends_on
            USING ERRCODE = 'check_violation', CONSTRAINT = 'btw_aangiften_tijdvak';
    END IF;

    RETURN NEW;
END $$;
CREATE TRIGGER tijdvak BEFORE INSERT OR UPDATE ON btw_aangiften
    FOR EACH ROW EXECUTE FUNCTION btw_aangifte_tijdvak();

CREATE FUNCTION journal_line_btw_tijdvak() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF NEW.btw_code IS NOT NULL AND EXISTS (
        SELECT FROM journal_entries e
          JOIN btw_aangiften a ON a.vereniging_id = e.vereniging_id AND e.booked_on BETWEEN a.starts_on AND a.ends_on
         WHERE e.vereniging_id = NEW.vereniging_id AND e.id = NEW.journal_entry_id) THEN
        RAISE EXCEPTION 'the btw tijdvak of entry % is aangegeven', NEW.journal_entry_id
            USING ERRCODE = 'check_violation', CONSTRAINT = 'btw_tijdvak_aangegeven';
    END IF;

    RETURN NEW;
END $$;
CREATE TRIGGER btw_tijdvak BEFORE INSERT ON journal_lines
    FOR EACH ROW EXECUTE FUNCTION journal_line_btw_tijdvak();

CREATE FUNCTION btw_status_tijdvak() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF EXISTS (SELECT FROM btw_aangiften
                WHERE vereniging_id = NEW.vereniging_id AND NEW.ingangsdatum BETWEEN starts_on AND ends_on) THEN
        RAISE EXCEPTION 'the btw status cannot start on % inside an aangegeven tijdvak', NEW.ingangsdatum
            USING ERRCODE = 'check_violation', CONSTRAINT = 'btw_tijdvak_aangegeven';
    END IF;

    RETURN NEW;
END $$;
CREATE TRIGGER aangegeven BEFORE INSERT OR UPDATE ON btw_status
    FOR EACH ROW EXECUTE FUNCTION btw_status_tijdvak();

ALTER TABLE btw_aangiften ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON btw_aangiften USING (vereniging_id = current_vereniging());
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("btw_aangiften", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.date("starts_on");
            table.date("ends_on");
            // NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-18 on #599): a tijdvak filed from the
            // package before a switch is marked as filed elsewhere, on the date given or none.
            table.boolean("elsewhere").default(false);
            table.date("aangegeven_on").nullable();
            table.unique(["vereniging_id", "starts_on"]);
            table.check(
                "btw_aangiften_aangegeven_on_check",
                db::raw!("elsewhere OR aangegeven_on IS NOT NULL"),
            );
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
