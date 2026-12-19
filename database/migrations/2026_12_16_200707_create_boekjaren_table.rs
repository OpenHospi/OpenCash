// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

const RULES: &str = "
-- The schema builder has no NULLS NOT DISTINCT: one first boekjaar, and one after each other.
ALTER TABLE boekjaren ADD CONSTRAINT boekjaren_vereniging_id_follows_unique
    UNIQUE NULLS NOT DISTINCT (vereniging_id, follows);

-- A boekjaar keeps the RGS version it opened with, and only the state moves; a vastgesteld boekjaar
-- never changes again.
CREATE FUNCTION boekjaar_final() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF TG_OP = 'DELETE' OR OLD.state = 'vastgesteld'
        OR to_jsonb(OLD) - 'state' - 'vastgesteld_on' <> to_jsonb(NEW) - 'state' - 'vastgesteld_on' THEN
        RAISE EXCEPTION 'boekjaar % cannot change', OLD.id USING ERRCODE = 'integrity_constraint_violation';
    END IF;

    RETURN NEW;
END $$;
CREATE TRIGGER final BEFORE UPDATE OR DELETE ON boekjaren
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION boekjaar_final();

-- A closed boekjaar keeps the RGS code each account had when it closed. An open boekjaar follows its
-- accounts while they are on its RGS version; once they moved to a later one, it keeps the codes
-- of its own version (Account::move_to_rgs), open or closed, reopened or not.
CREATE FUNCTION boekjaar_rgs_codes() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF OLD.state = 'open' THEN
        INSERT INTO boekjaar_accounts (vereniging_id, boekjaar_id, account_id, rgs_version, rgs_code)
        SELECT vereniging_id, NEW.id, id, rgs_version, rgs_code FROM accounts
         WHERE vereniging_id = NEW.vereniging_id AND rgs_version = NEW.rgs_version
        ON CONFLICT DO NOTHING;
    ELSIF NEW.state = 'open' THEN
        DELETE FROM boekjaar_accounts k USING accounts a
         WHERE k.vereniging_id = NEW.vereniging_id AND k.boekjaar_id = NEW.id
           AND a.vereniging_id = k.vereniging_id AND a.id = k.account_id AND a.rgs_version = NEW.rgs_version;
    END IF;

    RETURN NULL;
END $$;
CREATE TRIGGER rgs_codes AFTER UPDATE OF state ON boekjaren
    FOR EACH ROW WHEN ((OLD.state = 'open') <> (NEW.state = 'open')) EXECUTE FUNCTION boekjaar_rgs_codes();

CREATE FUNCTION boekjaar_account_closed() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF TG_OP = 'DELETE' AND EXISTS (SELECT FROM boekjaren
        WHERE vereniging_id = OLD.vereniging_id AND id = OLD.boekjaar_id AND state = 'open') THEN
        RETURN OLD;
    END IF;
    RAISE EXCEPTION 'the RGS code of account % in a closed boekjaar never changes', OLD.account_id
        USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = 'boekjaar_accounts_closed';
END $$;
CREATE TRIGGER closed BEFORE UPDATE OR DELETE ON boekjaar_accounts
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION boekjaar_account_closed();

ALTER TABLE boekjaren ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
ALTER TABLE boekjaar_accounts ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
ALTER TABLE boekjaar_reopenings ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON boekjaren USING (vereniging_id = current_vereniging());
CREATE POLICY vereniging ON boekjaar_accounts USING (vereniging_id = current_vereniging());
CREATE POLICY vereniging ON boekjaar_reopenings USING (vereniging_id = current_vereniging());
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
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
            // The RGS version its accounts use.
            table.text("rgs_version").default(db::raw!("current_rgs_version()"));
            // The day the retention schedule deleted the boekjaar; its row stays for the boekjaren after it.
            table.date("erased_on").nullable();
            table.unique(["vereniging_id", "id"]);
            table.unique(["vereniging_id", "id", "rgs_version"]);
            table.unique(["vereniging_id", "ends_on"]);
            table.check("boekjaren_ends_on_check", db::raw!("ends_on >= starts_on"));
            // NOTE: ODB OB aangifte rules 1029331 and 1029337: a btw tijdvak starts on the 1st and
            // ends on the last day of a month, so a boekjaar ends with a month and the next one
            // starts on the 1st. BW 2:10a lets the first one start on the founding day; it is not
            // twelve months, so its tijdvakken are calendar ones (Uitvoeringsregeling AWR 1994
            // art. 25 lid 1) (#276).
            table.check(
                "boekjaren_whole_months_check",
                db::raw!("(follows IS NULL OR extract(day FROM starts_on) = 1) AND extract(day FROM ends_on + 1) = 1"),
            );
            table.check("boekjaren_follows_check", db::raw!("follows = starts_on - 1"));
            table.check(
                "boekjaren_state_check",
                db::raw!("state IN ('open', 'afgesloten', 'vastgesteld')"),
            );
            table.check("boekjaren_vastgesteld_on_check", db::raw!("vastgesteld_on > ends_on"));
            // NOTE: BW 2:10a: the statuten set the boekjaar; another length than twelve months
            // needs the date of the founding or the statuten change.
            table.check(
                "boekjaren_twelve_months_check",
                db::raw!("statuten_on IS NOT NULL OR ends_on + 1 = starts_on + interval '12 months'"),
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
    tx.schema()
        .create("boekjaar_accounts", |table| {
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("boekjaar_id");
            table.foreign_id("account_id");
            table.text("rgs_version");
            table.text("rgs_code");
            table.boolean("rgs_bookable").default(true);
            table.primary(["boekjaar_id", "account_id"]);
            table
                .foreign(["vereniging_id", "boekjaar_id", "rgs_version"])
                .references("boekjaren", ["vereniging_id", "id", "rgs_version"]);
            table
                .foreign(["vereniging_id", "account_id"])
                .references("accounts", ["vereniging_id", "id"]);
            table
                .foreign(["rgs_version", "rgs_code", "rgs_bookable"])
                .references("rgs_codes", ["version", "code", "bookable"]);
            table.check("boekjaar_accounts_rgs_bookable_check", db::raw!("rgs_bookable"));
        })
        .await?;
    // Each time a closed boekjaar opens again, who did it and why; the reason is encrypted as record
    // `boekjaar_reopenings/<id>/reason`.
    tx.schema()
        .create("boekjaar_reopenings", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("boekjaar_id");
            table.foreign_id("reopened_by");
            table.timestamp_tz("reopened_at").use_current();
            table.binary("reason");
            table.unique(["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "boekjaar_id"])
                .references("boekjaren", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "reopened_by"])
                .references("users", ["vereniging_id", "id"]);
            table.check(
                "boekjaar_reopenings_reason_check",
                db::raw!("length(reason) > 29 AND get_byte(reason, 0) = 1"),
            );
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
