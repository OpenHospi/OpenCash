// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::db::{self, Transaction};

// NOTE: BW 2:10a: the statuten set the boekjaar. A boekjaar of another length than twelve
// months needs the date of the founding or the statuten change; each starts after the last.
// The first day after the months that start on `start`; a month without that day ends with it.
const MONTHS_AFTER: &str = "
CREATE FUNCTION months_after(start date, months integer) RETURNS date
    LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE
    RETURN (start + make_interval(months => months))::date
        + (extract(day FROM start + make_interval(months => months)) <> extract(day FROM start))::integer;
";

const RULES: &str = "
-- The schema builder has no NULLS NOT DISTINCT: one first boekjaar, and one after each other.
ALTER TABLE boekjaren ADD CONSTRAINT boekjaren_vereniging_id_follows_unique
    UNIQUE NULLS NOT DISTINCT (vereniging_id, follows);

-- NOTE: Uitvoeringsregeling AWR 1994 art. 25 lid 1 and 2: calendar quarters, or boekjaarkwartalen
-- for a boekjaar of twelve months that is not the calendar year.
CREATE FUNCTION btw_tijdvakken(starts_on date, ends_on date) RETURNS SETOF daterange
    LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE
BEGIN ATOMIC
    SELECT daterange(months_after(starts_on, 3 * q), months_after(starts_on, 3 * q + 3))
      FROM generate_series(0, 3) q
     WHERE ends_on + 1 = months_after(starts_on, 12)
    UNION ALL
    SELECT daterange(starts_on, ends_on, '[]') * daterange(q::date, (q + interval '3 months')::date)
      FROM generate_series(date_trunc('quarter', starts_on::timestamp), ends_on::timestamp, interval '3 months') q
     WHERE ends_on + 1 <> months_after(starts_on, 12);
END;

-- Only the state moves, and a vastgesteld boekjaar never changes again.
CREATE FUNCTION boekjaar_final() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' OR OLD.state = 'vastgesteld'
        OR to_jsonb(OLD) - 'state' - 'vastgesteld_on' <> to_jsonb(NEW) - 'state' - 'vastgesteld_on' THEN
        RAISE EXCEPTION 'boekjaar % cannot change', OLD.id USING ERRCODE = 'integrity_constraint_violation';
    END IF;

    RETURN NEW;
END $$;
CREATE TRIGGER final BEFORE UPDATE OR DELETE ON boekjaren FOR EACH ROW EXECUTE FUNCTION boekjaar_final();

ALTER TABLE boekjaren ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON boekjaren USING (vereniging_id = current_vereniging());
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(MONTHS_AFTER).unprepared().await?;
    tx.schema()
        .create("boekjaren", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.date("starts_on");
            table.date("ends_on");
            table.date("statuten_on").nullable();
            table.date("follows").nullable();
            table.text("state").default("open");
            table.date("vastgesteld_on").nullable();
            table.unique(["vereniging_id", "id"]);
            table.unique(["vereniging_id", "ends_on"]);
            table.check("boekjaren_ends_on_check", db::raw!("ends_on >= starts_on"));
            table.check("boekjaren_follows_check", db::raw!("follows = starts_on - 1"));
            table.check(
                "boekjaren_state_check",
                db::raw!("state IN ('open', 'afgesloten', 'vastgesteld')"),
            );
            table.check("boekjaren_vastgesteld_on_check", db::raw!("vastgesteld_on > ends_on"));
            table.check(
                "boekjaren_twelve_months_check",
                db::raw!("statuten_on IS NOT NULL OR ends_on + 1 = months_after(starts_on, 12)"),
            );
            table.check(
                "boekjaren_vastgesteld_check",
                db::raw!("(vastgesteld_on IS NOT NULL) = (state = 'vastgesteld')"),
            );
        })
        .await?;
    // A foreign key inside `create` comes before the unique key it refers to.
    tx.schema()
        .alter("boekjaren", |table| {
            table
                .foreign(["vereniging_id", "follows"])
                .references("boekjaren", ["vereniging_id", "ends_on"]);
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
