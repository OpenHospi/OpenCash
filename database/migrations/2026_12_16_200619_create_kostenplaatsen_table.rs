// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// A result line without a kostenplaats falls back to the standard one, Algemeen, so every
// vereniging has exactly one: the vereniging is refused at commit without it, a second is refused,
// and the standard one never loses its flag, goes inactive or is deleted. Lines and accounts refer
// to a kostenplaats by id without ON DELETE, so a used one cannot be deleted either.
// NOTE: PostgreSQL 18 documentation, CREATE TRIGGER: a deferred constraint trigger fires at commit,
// after the scope reset the vereniging, so the check reads as the row's own vereniging.
const RULES: &str = "
CREATE UNIQUE INDEX kostenplaatsen_standard ON kostenplaatsen (vereniging_id) WHERE standard;

CREATE FUNCTION kostenplaats_standard_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    RAISE EXCEPTION 'kostenplaats % is the standard kostenplaats and stays so', OLD.id
        USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = 'kostenplaatsen_standard_kept';
END $$;
CREATE TRIGGER standard_kept BEFORE DELETE ON kostenplaatsen
    FOR EACH ROW WHEN (OLD.standard) EXECUTE FUNCTION kostenplaats_standard_kept();
CREATE TRIGGER standard_fixed BEFORE UPDATE ON kostenplaatsen
    FOR EACH ROW WHEN (OLD.standard IS DISTINCT FROM NEW.standard) EXECUTE FUNCTION kostenplaats_standard_kept();

CREATE FUNCTION vereniging_standard_kostenplaats() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
DECLARE
    scope text := current_setting('opencash.vereniging_id', true);
    found boolean;
BEGIN
    PERFORM set_config('opencash.vereniging_id', NEW.id::text, true);
    found := EXISTS (SELECT FROM kostenplaatsen WHERE vereniging_id = NEW.id AND standard);
    PERFORM set_config('opencash.vereniging_id', coalesce(scope, ''), true);
    IF NOT found THEN
        RAISE EXCEPTION 'vereniging % has no standard kostenplaats', NEW.id
            USING ERRCODE = 'check_violation', CONSTRAINT = 'kostenplaatsen_standard_exists';
    END IF;

    RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER standard_kostenplaats AFTER INSERT ON verenigingen DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION vereniging_standard_kostenplaats();

ALTER TABLE kostenplaatsen ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON kostenplaatsen USING (vereniging_id = current_vereniging());
ALTER TABLE subkostenplaatsen ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON subkostenplaatsen USING (vereniging_id = current_vereniging());
ALTER TABLE kostenplaatsgroepen ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON kostenplaatsgroepen USING (vereniging_id = current_vereniging());
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("kostenplaatsen", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.integer("number");
            // Encrypted like a person field.
            table.binary("name");
            // Only the overview shows a commissie apart; the flag grants no role, access or right.
            table.boolean("is_commissie").default(false);
            // An inactive kostenplaats leaves the booking selects and stays in every report.
            table.boolean("active").default(true);
            table.boolean("standard").default(false);
            table.unique(["vereniging_id", "id"]);
            table.unique(["vereniging_id", "number"]);
            table.check("kostenplaatsen_number_digits", db::raw!("number BETWEEN 100 AND 999"));
            table.check(
                "kostenplaatsen_name_check",
                db::raw!("length(name) >= 29 AND get_byte(name, 0) = 1"),
            );
            table.check("kostenplaatsen_standard_active", db::raw!("active OR NOT standard"));
        })
        .await?;
    // A subkostenplaats hangs under one kostenplaats with two digits of its own ("210.01"). Lines
    // refer to the triple, so a used one can be neither deleted nor moved to another kostenplaats.
    tx.schema()
        .create("subkostenplaatsen", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("kostenplaats_id");
            table.small_integer("number");
            // Encrypted like a kostenplaats name, so the application keeps names unique.
            table.binary("name");
            table.boolean("active").default(true);
            table.unique(["vereniging_id", "kostenplaats_id", "id"]);
            table.unique(["vereniging_id", "kostenplaats_id", "number"]);
            table
                .foreign(["vereniging_id", "kostenplaats_id"])
                .references("kostenplaatsen", ["vereniging_id", "id"]);
            table.check("subkostenplaatsen_number_digits", db::raw!("number BETWEEN 1 AND 99"));
            table.check(
                "subkostenplaatsen_name_check",
                db::raw!("length(name) >= 29 AND get_byte(name, 0) = 1"),
            );
        })
        .await?;
    // A group names one range of a hundred kostenplaats numbers ("300 Commissies"); reports show
    // it as a heading.
    tx.schema()
        .create("kostenplaatsgroepen", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.small_integer("start");
            // Encrypted like a kostenplaats name.
            table.binary("name");
            table.unique(["vereniging_id", "start"]);
            table.check(
                "kostenplaatsgroepen_start_hundred",
                db::raw!("start BETWEEN 100 AND 900 AND start % 100 = 0"),
            );
            table.check(
                "kostenplaatsgroepen_name_check",
                db::raw!("length(name) >= 29 AND get_byte(name, 0) = 1"),
            );
        })
        .await?;
    // The schema builder has no partial index, trigger or row-level security.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
