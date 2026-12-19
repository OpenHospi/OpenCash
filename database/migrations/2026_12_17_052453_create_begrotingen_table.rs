// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: docs/ARCHITECTURE.md 4.5 (owner, 2026-12-15): a begroting is voorlopig until the ALV
// adopts it; a change after that is a herbegroting, a new version. So the date of adoption is set
// once, and an adopted version and its lines never change again.
// The name stays writable, because a new data key re-encrypts it under the same plaintext.
const RULES: &str = "
CREATE FUNCTION begroting_adopted() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF OLD.adopted_on IS NOT NULL
        AND (TG_OP = 'DELETE' OR to_jsonb(OLD) - 'name' <> to_jsonb(NEW) - 'name') THEN
        RAISE EXCEPTION 'begroting % is adopted and never changes', OLD.id
            USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = 'begrotingen_adopted';
    END IF;

    RETURN CASE TG_OP WHEN 'DELETE' THEN OLD ELSE NEW END;
END $$;
CREATE TRIGGER adopted BEFORE UPDATE OR DELETE ON begrotingen
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION begroting_adopted();

-- The lines of a version, per kostenplaats and per reserve, change only while it is voorlopig.
CREATE FUNCTION begroting_regel_adopted() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
DECLARE
    row record;
BEGIN
    IF TG_OP = 'DELETE' THEN
        row := OLD;
    ELSE
        row := NEW;
    END IF;
    IF EXISTS (SELECT FROM begrotingen
        WHERE vereniging_id = row.vereniging_id AND id = row.begroting_id AND adopted_on IS NOT NULL)
        OR (TG_OP = 'UPDATE' AND OLD.begroting_id <> NEW.begroting_id) THEN
        RAISE EXCEPTION 'begroting % is adopted and never changes', row.begroting_id
            USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = 'begrotingen_adopted';
    END IF;

    RETURN row;
END $$;
CREATE TRIGGER adopted BEFORE INSERT OR UPDATE OR DELETE ON begroting_regels
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION begroting_regel_adopted();
CREATE TRIGGER adopted BEFORE INSERT OR UPDATE OR DELETE ON begroting_reserves
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION begroting_regel_adopted();

-- A reserve is an account of the eigen vermogen other than the result and the algemene reserve,
-- which takes what is left of the result (decision on #859, 2026-12-19).
CREATE FUNCTION begroting_reserve_account() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF NOT EXISTS (SELECT FROM accounts a
        WHERE a.vereniging_id = NEW.vereniging_id AND a.id = NEW.account_id AND a.rgs_code LIKE 'BEiv%'
          AND a.rgs_code <> 'BEivOreRvh' AND a.rgs_code NOT LIKE 'BEivOvrAlr%') THEN
        RAISE EXCEPTION 'account % is no reserve', NEW.account_id
            USING ERRCODE = 'check_violation', CONSTRAINT = 'begroting_reserves_account';
    END IF;

    RETURN NEW;
END $$;
CREATE TRIGGER reserve BEFORE INSERT OR UPDATE OF account_id ON begroting_reserves
    FOR EACH ROW EXECUTE FUNCTION begroting_reserve_account();

ALTER TABLE begrotingen ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON begrotingen USING (vereniging_id = current_vereniging());
ALTER TABLE begroting_regels ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON begroting_regels USING (vereniging_id = current_vereniging());
ALTER TABLE begroting_reserves ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON begroting_reserves USING (vereniging_id = current_vereniging());
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // One version of the begroting of a boekjaar: the first is the begroting, each later one a
    // herbegroting. Onvoorzien is begrote lasten that belong to no kostenplaats.
    tx.schema()
        .create("begrotingen", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("boekjaar_id");
            table.small_integer("version");
            // Encrypted like a kostenplaats name.
            table.binary("name");
            // The day the ALV adopted it; without one it is voorlopig.
            table.date("adopted_on").nullable();
            table.big_integer("onvoorzien").default(0);
            table.unique(["vereniging_id", "id"]);
            table.unique(["vereniging_id", "boekjaar_id", "version"]);
            table
                .foreign(["vereniging_id", "boekjaar_id"])
                .references("boekjaren", ["vereniging_id", "id"]);
            table.check("begrotingen_version_check", db::raw!("version >= 1"));
            table.check("begrotingen_onvoorzien_check", db::raw!("onvoorzien >= 0"));
            table.check(
                "begrotingen_name_check",
                db::raw!("length(name) >= 29 AND get_byte(name, 0) = 1"),
            );
        })
        .await?;
    // The begrote baten and lasten of one kostenplaats in one version; the saldo is computed.
    tx.schema()
        .create("begroting_regels", |table| {
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("begroting_id");
            table.foreign_id("kostenplaats_id");
            table.big_integer("baten");
            table.big_integer("lasten");
            table.primary(["begroting_id", "kostenplaats_id"]);
            table
                .foreign(["vereniging_id", "begroting_id"])
                .references("begrotingen", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "kostenplaats_id"])
                .references("kostenplaatsen", ["vereniging_id", "id"]);
            table.check("begroting_regels_baten_check", db::raw!("baten >= 0"));
            table.check("begroting_regels_lasten_check", db::raw!("lasten >= 0"));
        })
        .await?;
    // The planned toevoeging to and onttrekking from one reserve in one version, which the budget
    // report shows under the baten and lasten (docs/ARCHITECTURE.md 4.5, #859).
    tx.schema()
        .create("begroting_reserves", |table| {
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("begroting_id");
            table.foreign_id("account_id");
            table.big_integer("toevoeging");
            table.big_integer("onttrekking");
            table.primary(["begroting_id", "account_id"]);
            table
                .foreign(["vereniging_id", "begroting_id"])
                .references("begrotingen", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "account_id"])
                .references("accounts", ["vereniging_id", "id"]);
            table.check("begroting_reserves_toevoeging_check", db::raw!("toevoeging >= 0"));
            table.check("begroting_reserves_onttrekking_check", db::raw!("onttrekking >= 0"));
        })
        .await?;
    // The schema builder has no trigger or row-level security.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
