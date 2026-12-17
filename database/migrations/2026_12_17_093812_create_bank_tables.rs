// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: BW 2:10 lid 1 and AWR art. 52 lid 1: a bank line is a source record of the administratie,
// so it is never deleted and only gets its entry once; a data key replacement rewrites its
// ciphertext and blind indexes as the rekey user only (docs/ARCHITECTURE.md 4.1).
const RULES: &str = "
CREATE FUNCTION bank_lines_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF TG_OP = 'UPDATE' AND OLD.journal_entry_id IS NULL AND NEW.journal_entry_id IS NOT NULL
        AND (NEW.id, NEW.vereniging_id, NEW.bank_account_id, NEW.bank_statement_id, NEW.line_key, NEW.booked_on,
             NEW.cents, NEW.details, NEW.counterparty_index)
            IS NOT DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.bank_account_id, OLD.bank_statement_id, OLD.line_key,
             OLD.booked_on, OLD.cents, OLD.details, OLD.counterparty_index) THEN
        RETURN NEW;
    END IF;
    IF TG_OP = 'UPDATE' AND current_user = 'opencash_rekey'
        AND (NEW.id, NEW.vereniging_id, NEW.bank_account_id, NEW.bank_statement_id, NEW.booked_on, NEW.cents,
             NEW.journal_entry_id)
            IS NOT DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.bank_account_id, OLD.bank_statement_id,
             OLD.booked_on, OLD.cents, OLD.journal_entry_id) THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION 'a bank line is kept, and gets its entry once'
        USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = 'bank_lines_kept';
END $$;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON bank_lines
    FOR EACH ROW EXECUTE FUNCTION bank_lines_kept();
CREATE FUNCTION bank_lines_not_truncated() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    RAISE EXCEPTION 'bank lines are kept' USING ERRCODE = 'integrity_constraint_violation';
END $$;
CREATE TRIGGER kept_whole BEFORE TRUNCATE ON bank_lines
    FOR EACH STATEMENT EXECUTE FUNCTION bank_lines_not_truncated();

-- NOTE: RGS 3.9: BLimBan holds the bank accounts, so only such an account takes a bank account.
CREATE FUNCTION bank_account_ledger() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF NOT EXISTS (SELECT FROM accounts WHERE vereniging_id = NEW.vereniging_id AND id = NEW.account_id
                     AND rgs_code LIKE 'BLimBan%') THEN
        RAISE EXCEPTION 'a bank account books to a bank account of the ledger'
            USING ERRCODE = 'check_violation', CONSTRAINT = 'bank_accounts_ledger';
    END IF;

    RETURN NEW;
END $$;
CREATE TRIGGER ledger BEFORE INSERT OR UPDATE OF account_id ON bank_accounts
    FOR EACH ROW EXECUTE FUNCTION bank_account_ledger();

ALTER TABLE bank_accounts ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON bank_accounts USING (vereniging_id = current_vereniging());
ALTER TABLE bank_statements ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON bank_statements USING (vereniging_id = current_vereniging());
ALTER TABLE bank_lines ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON bank_lines USING (vereniging_id = current_vereniging());

GRANT SELECT (id, vereniging_id, details, line_key, counterparty_index), UPDATE (details, line_key, counterparty_index)
    ON bank_lines TO opencash_rekey;
";

// A bank account of the vereniging, its imported statements and their lines. The IBANs and the
// details of a line (counterparty, description, the line key) are encrypted under the vereniging's
// key; the blind indexes find an IBAN and a line key by exact match, and keep a line stored once.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("bank_accounts", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("account_id");
            // Encrypted as record `bank_accounts/<id>/iban`.
            table.binary("iban");
            table.binary("iban_index");
            // The penningmeester who declared the account the vereniging's own.
            table.foreign_id("declared_by");
            table.timestamp_tz("declared_at").use_current();
            table.unique(["vereniging_id", "id"]);
            table.unique(["vereniging_id", "account_id"]);
            table.unique(["vereniging_id", "iban_index"]);
            table
                .foreign(["vereniging_id", "account_id"])
                .references("accounts", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "declared_by"])
                .references("users", ["vereniging_id", "id"]);
            table.check(
                "bank_accounts_iban_check",
                db::raw!("length(iban) > 29 AND get_byte(iban, 0) = 1"),
            );
        })
        .await?;
    tx.schema()
        .create("bank_statements", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("bank_account_id");
            table.foreign_id("imported_by");
            table.timestamp_tz("imported_at").use_current();
            // The booked balances, in cents, credit positive.
            table.date("opening_on");
            table.big_integer("opening_cents");
            table.date("closing_on");
            table.big_integer("closing_cents");
            // The opening balance differs from the closing balance of the statement before it.
            table.boolean("gap");
            table.unique(["vereniging_id", "id"]);
            table.index(["vereniging_id", "bank_account_id", "closing_on"]);
            table
                .foreign(["vereniging_id", "bank_account_id"])
                .references("bank_accounts", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "imported_by"])
                .references("users", ["vereniging_id", "id"]);
            table.check("bank_statements_dates_check", db::raw!("opening_on <= closing_on"));
        })
        .await?;
    tx.schema()
        .create("bank_lines", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("bank_account_id");
            table.foreign_id("bank_statement_id");
            // The blind index of the line key, which also stays in `details`.
            table.binary("line_key");
            table.date("booked_on");
            // Credit positive: money in on the bank account.
            table.big_integer("cents");
            // Encrypted as record `bank_lines/<id>/details`.
            table.binary("details");
            // The blind index of the counterparty's IBAN.
            table.binary("counterparty_index").nullable();
            table.foreign_id("journal_entry_id").nullable();
            table.unique(["vereniging_id", "id"]);
            table.unique(["vereniging_id", "bank_account_id", "line_key"]);
            table.unique(["vereniging_id", "journal_entry_id"]);
            table.index(["vereniging_id", "counterparty_index"]);
            table
                .foreign(["vereniging_id", "bank_account_id"])
                .references("bank_accounts", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "bank_statement_id"])
                .references("bank_statements", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "journal_entry_id"])
                .references("journal_entries", ["vereniging_id", "id"]);
            table.check(
                "bank_lines_details_check",
                db::raw!("length(details) > 29 AND get_byte(details, 0) = 1"),
            );
            table.check("bank_lines_cents_check", db::raw!("cents <> 0"));
        })
        .await?;
    // The schema builder has no trigger, row-level security or grant.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
