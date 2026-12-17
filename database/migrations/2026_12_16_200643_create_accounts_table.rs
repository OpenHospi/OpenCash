// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: BW 2:10 lid 1 and AWR art. 52 lid 1: postings stay readable on their account, so an
// account with postings is never deleted, keeps its balans or result side, and is disabled only
// when no open boekjaar shows a balance on it; a merge is a transfer entry.
// A balans account carries its balance into the next boekjaar; a result account starts at zero.
const RULES: &str = "
CREATE FUNCTION account_postings_kept() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    posted boolean := EXISTS (SELECT FROM journal_lines WHERE vereniging_id = OLD.vereniging_id AND account_id = OLD.id);
BEGIN
    IF TG_OP = 'DELETE' AND posted THEN
        RAISE EXCEPTION 'account % has postings and is never deleted; disable it instead', OLD.number
            USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = 'accounts_postings_kept';
    ELSIF TG_OP = 'DELETE' THEN
        RETURN OLD;
    END IF;
    IF posted AND left(NEW.rgs_code, 1) <> left(OLD.rgs_code, 1) THEN
        RAISE EXCEPTION 'account % has postings and stays on the % side', OLD.number, left(OLD.rgs_code, 1)
            USING ERRCODE = 'check_violation', CONSTRAINT = 'accounts_side_kept';
    END IF;
    IF posted AND OLD.enabled AND NOT NEW.enabled AND EXISTS (
        SELECT FROM boekjaren b
         WHERE b.vereniging_id = OLD.vereniging_id AND b.state = 'open'
           AND (SELECT coalesce(sum(l.amount), 0)
                  FROM journal_lines l
                  JOIN journal_entries e ON e.vereniging_id = l.vereniging_id AND e.id = l.journal_entry_id
                 WHERE l.vereniging_id = OLD.vereniging_id AND l.account_id = OLD.id AND e.booked_on <= b.ends_on
                   AND (OLD.rgs_code LIKE 'B%' OR e.booked_on >= b.starts_on)) <> 0) THEN
        RAISE EXCEPTION 'account % has a balance in an open boekjaar; transfer it with an entry first', OLD.number
            USING ERRCODE = 'check_violation', CONSTRAINT = 'accounts_disabled_balance';
    END IF;

    RETURN NEW;
END $$;
CREATE TRIGGER postings_kept BEFORE UPDATE OR DELETE ON accounts
    FOR EACH ROW EXECUTE FUNCTION account_postings_kept();

ALTER TABLE accounts ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON accounts USING (vereniging_id = current_vereniging());
";

// An account number has the vereniging's length, checked at commit so the penningmeester can
// renumber every account and change the length in one transaction. A disabled account keeps its
// number. A kostenplaats may have its own kas or bank account, still the vereniging's.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE FUNCTION current_account_number_length() RETURNS smallint LANGUAGE sql STABLE
             RETURN (SELECT account_number_length FROM verenigingen WHERE id = current_vereniging())",
    )
    .unprepared()
    .await?;
    tx.schema()
        .create("accounts", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.text("number");
            table
                .small_integer("number_length")
                .default(db::raw!("current_account_number_length()"));
            table.text("name");
            table.text("name_en");
            table.text("rgs_version").default("3.9");
            table.text("rgs_code");
            table.boolean("rgs_bookable").default(true);
            table.text("show_when");
            table.boolean("enabled");
            table.foreign_id("kostenplaats_id").nullable();
            table.unique(["vereniging_id", "id"]);
            table.unique(["vereniging_id", "number"]);
            table
                .foreign(["vereniging_id", "number_length"])
                .references("verenigingen", ["id", "account_number_length"])
                .initially_deferred();
            table
                .foreign(["rgs_version", "rgs_code", "rgs_bookable"])
                .references("rgs_codes", ["version", "code", "bookable"]);
            table
                .foreign(["vereniging_id", "kostenplaats_id"])
                .references("kostenplaatsen", ["vereniging_id", "id"]);
            table.check(
                "accounts_number_check",
                db::raw!("number ~ '^[0-9]+$' AND length(number) = number_length"),
            );
            table.check("accounts_rgs_bookable_check", db::raw!("rgs_bookable"));
            table.check(
                "accounts_show_when_check",
                db::raw!("show_when IN ('altijd', 'btw-plichtig', 'vpb-plichtig', 'voorraad', 'boekverkoop')"),
            );
            table.check(
                "accounts_kostenplaats_check",
                db::raw!("kostenplaats_id IS NULL OR rgs_code LIKE 'BLimKas%' OR rgs_code LIKE 'BLimBan%'"),
            );
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
