// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: BW 2:10 lid 1 and AWR art. 52 lid 1: a bank line is a source record of the administratie,
// so it is never deleted; only a waiting line read through Ponto takes the bank's own correction,
// and the other five updates below leave its account, statement, date and amount as they came.
const RULES: &str = "
CREATE FUNCTION bank_lines_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    -- A waiting line read through Ponto takes the values the bank corrected (docs/ARCHITECTURE.md 5);
    -- the rekey user, which cannot read statements, never does.
    IF TG_OP = 'UPDATE' AND current_user <> 'opencash_rekey'
        AND OLD.journal_entry_id IS NULL AND NEW.journal_entry_id IS NULL
        AND (NEW.id, NEW.vereniging_id, NEW.bank_account_id, NEW.bank_statement_id, NEW.line_key,
             NEW.line_key_version, NEW.possible_duplicate_of, NEW.duplicate, NEW.bank_changes, NEW.bank_changes_seen)
            IS NOT DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.bank_account_id, OLD.bank_statement_id, OLD.line_key,
             OLD.line_key_version, OLD.possible_duplicate_of, OLD.duplicate, OLD.bank_changes, OLD.bank_changes_seen)
    THEN
        IF EXISTS (SELECT FROM bank_statements s
                    WHERE s.vereniging_id = OLD.vereniging_id AND s.id = OLD.bank_statement_id AND s.source = 'ponto') THEN
            RETURN NEW;
        END IF;
    END IF;
    IF TG_OP = 'UPDATE'
        AND (NEW.id, NEW.vereniging_id, NEW.bank_account_id, NEW.bank_statement_id, NEW.booked_on, NEW.cents,
             NEW.possible_duplicate_of)
            IS NOT DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.bank_account_id, OLD.bank_statement_id,
             OLD.booked_on, OLD.cents, OLD.possible_duplicate_of) THEN
        -- The booking: the line gets its entry once.
        IF OLD.journal_entry_id IS NULL AND NEW.journal_entry_id IS NOT NULL
            AND (NEW.line_key, NEW.line_key_version, NEW.details, NEW.counterparty_index, NEW.duplicate,
                 NEW.bank_changes, NEW.bank_changes_seen)
                IS NOT DISTINCT FROM (OLD.line_key, OLD.line_key_version, OLD.details, OLD.counterparty_index,
                 OLD.duplicate, OLD.bank_changes, OLD.bank_changes_seen) THEN
            RETURN NEW;
        END IF;
        -- The penningmeester decides once on a possible duplicate that waits.
        IF OLD.possible_duplicate_of IS NOT NULL AND OLD.duplicate IS NULL AND NEW.duplicate IS NOT NULL
            AND OLD.journal_entry_id IS NULL
            AND (NEW.line_key, NEW.line_key_version, NEW.details, NEW.counterparty_index, NEW.journal_entry_id,
                 NEW.bank_changes, NEW.bank_changes_seen)
                IS NOT DISTINCT FROM (OLD.line_key, OLD.line_key_version, OLD.details, OLD.counterparty_index,
                 OLD.journal_entry_id, OLD.bank_changes, OLD.bank_changes_seen) THEN
            RETURN NEW;
        END IF;
        -- A booked line keeps its values: a read notes what the bank changed, the penningmeester marks it seen.
        IF OLD.journal_entry_id IS NOT NULL
            AND (NEW.line_key, NEW.line_key_version, NEW.details, NEW.counterparty_index, NEW.journal_entry_id,
                 NEW.duplicate)
                IS NOT DISTINCT FROM (OLD.line_key, OLD.line_key_version, OLD.details, OLD.counterparty_index,
                 OLD.journal_entry_id, OLD.duplicate) THEN
            RETURN NEW;
        END IF;
        -- A line stored under key version 1 moves to version 2, with the key in its details.
        IF OLD.line_key_version = 1 AND NEW.line_key_version = 2
            AND (NEW.counterparty_index, NEW.journal_entry_id, NEW.duplicate, NEW.bank_changes, NEW.bank_changes_seen)
                IS NOT DISTINCT FROM (OLD.counterparty_index, OLD.journal_entry_id, OLD.duplicate, OLD.bank_changes,
                 OLD.bank_changes_seen) THEN
            RETURN NEW;
        END IF;
        -- The rekey user rewrites the ciphertexts and the blind indexes only.
        IF current_user = 'opencash_rekey'
            AND (NEW.line_key_version, NEW.journal_entry_id, NEW.duplicate, NEW.bank_changes_seen)
                IS NOT DISTINCT FROM (OLD.line_key_version, OLD.journal_entry_id, OLD.duplicate,
                 OLD.bank_changes_seen)
            AND (NEW.bank_changes IS NULL) = (OLD.bank_changes IS NULL) THEN
            RETURN NEW;
        END IF;
    END IF;
    RAISE EXCEPTION 'a bank line is kept, and gets its entry once'
        USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = 'bank_lines_kept';
END $$;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON bank_lines
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION bank_lines_kept();
CREATE FUNCTION bank_lines_not_truncated() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    RAISE EXCEPTION 'bank lines are kept' USING ERRCODE = 'integrity_constraint_violation';
END $$;
CREATE TRIGGER kept_whole BEFORE TRUNCATE ON bank_lines
    FOR EACH STATEMENT EXECUTE FUNCTION bank_lines_not_truncated();

-- A line in another currency is kept as it came too: it gets its entry once, and the rekey user
-- rewrites its ciphertexts and blind index only.
CREATE FUNCTION bank_foreign_lines_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF TG_OP = 'UPDATE'
        AND (NEW.id, NEW.vereniging_id, NEW.bank_account_id, NEW.booked_on, NEW.currency, NEW.amount)
            IS NOT DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.bank_account_id, OLD.booked_on, OLD.currency,
             OLD.amount) THEN
        IF OLD.journal_entry_id IS NULL AND NEW.journal_entry_id IS NOT NULL
            AND (NEW.key, NEW.key_index, NEW.details) IS NOT DISTINCT FROM (OLD.key, OLD.key_index, OLD.details) THEN
            RETURN NEW;
        END IF;
        IF current_user = 'opencash_rekey' AND NEW.journal_entry_id IS NOT DISTINCT FROM OLD.journal_entry_id THEN
            RETURN NEW;
        END IF;
    END IF;
    RAISE EXCEPTION 'a bank line in another currency is kept, and gets its entry once'
        USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = 'bank_foreign_lines_kept';
END $$;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON bank_foreign_lines
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION bank_foreign_lines_kept();
CREATE TRIGGER kept_whole BEFORE TRUNCATE ON bank_foreign_lines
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
ALTER TABLE bank_foreign_lines ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON bank_foreign_lines USING (vereniging_id = current_vereniging());

GRANT SELECT (id, vereniging_id, details, line_key, counterparty_index, bank_changes),
    UPDATE (details, line_key, counterparty_index, bank_changes)
    ON bank_lines TO opencash_rekey;
GRANT SELECT (id, vereniging_id, key, key_index, details), UPDATE (key, key_index, details)
    ON bank_foreign_lines TO opencash_rekey;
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
            // `upload`, a statement file the penningmeester uploaded, or `ponto`, the new lines of one
            // read through Ponto Connect, which gives no booked balances (docs/ARCHITECTURE.md 5.2).
            table.text("source").default("upload");
            // The penningmeester who uploaded; a read through Ponto runs on the schedule.
            table.foreign_id("imported_by").nullable();
            table.timestamp_tz("imported_at").use_current();
            // The period, and for an upload the booked balances in cents, credit positive.
            table.date("opening_on");
            table.big_integer("opening_cents").nullable();
            table.date("closing_on");
            table.big_integer("closing_cents").nullable();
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
            // An upload carries the bank's booked balances; a read through Ponto none, so no gap.
            table.check(
                "bank_statements_source_check",
                db::raw!(
                    "(source = 'upload' AND imported_by IS NOT NULL AND opening_cents IS NOT NULL
                      AND closing_cents IS NOT NULL)
                     OR (source = 'ponto' AND opening_cents IS NULL AND closing_cents IS NULL AND NOT gap)"
                ),
            );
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
            // The version of the derived line key it was stored under (`opencash_bank::LINE_KEY_VERSION`);
            // version 1 left a payment's additional text out of the key.
            table.small_integer("line_key_version");
            table.date("booked_on");
            // Credit positive: money in on the bank account.
            table.big_integer("cents");
            // Encrypted as record `bank_lines/<id>/details`.
            table.binary("details");
            // The blind index of the counterparty's IBAN.
            table.binary("counterparty_index").nullable();
            table.foreign_id("journal_entry_id").nullable();
            // A line read again whose key version 1 matches more than one line of its day is stored
            // as a possible duplicate of the stored line; the penningmeester confirms it as a
            // duplicate, which takes it out of Te verwerken without an entry, or keeps it
            // (docs/ARCHITECTURE.md 5, #564).
            table.foreign_id("possible_duplicate_of").nullable();
            table.text("duplicate").nullable();
            // The values the bank gives for a line read through Ponto after it was booked, encrypted as
            // record `bank_lines/<id>/bank_changes`, and whether the penningmeester saw them; the line
            // keeps its own values (#1036, #1105).
            table.binary("bank_changes").nullable();
            table.boolean("bank_changes_seen").default(false);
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
            table.check(
                "bank_lines_line_key_version_check",
                db::raw!("line_key_version IN (1, 2)"),
            );
            table.check(
                "bank_lines_duplicate_check",
                db::raw!(
                    "duplicate IS NULL OR (duplicate IN ('confirmed', 'kept') AND possible_duplicate_of IS NOT NULL)"
                ),
            );
            table.check(
                "bank_lines_bank_changes_check",
                db::raw!(
                    "bank_changes IS NULL OR (journal_entry_id IS NOT NULL AND length(bank_changes) > 29
                     AND get_byte(bank_changes, 0) = 1)"
                ),
            );
            table.check(
                "bank_lines_duplicate_unbooked_check",
                db::raw!("duplicate IS DISTINCT FROM 'confirmed' OR journal_entry_id IS NULL"),
            );
        })
        .await?;
    // NOTE: reliability.md, Money: a line in another currency than the euro is never turned into
    // euros or added to a euro sum, so it is kept apart, as Ponto gave it, until the penningmeester
    // books it at the euro amount they enter (#1124).
    tx.schema()
        .create("bank_foreign_lines", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("bank_account_id");
            // The line key, encrypted as record `bank_foreign_lines/<id>/key`, and its blind index,
            // which keeps the line stored once.
            table.binary("key");
            table.binary("key_index");
            table.date("booked_on");
            table.text("currency");
            // The amount in `currency` as the exact decimal Ponto gave, credit positive.
            table.text("amount");
            // The counterparty and the texts, encrypted as record `bank_foreign_lines/<id>/details`.
            table.binary("details");
            table.foreign_id("journal_entry_id").nullable();
            table.unique(["vereniging_id", "bank_account_id", "key_index"]);
            table.unique(["vereniging_id", "journal_entry_id"]);
            table
                .foreign(["vereniging_id", "bank_account_id"])
                .references("bank_accounts", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "journal_entry_id"])
                .references("journal_entries", ["vereniging_id", "id"]);
            table.check(
                "bank_foreign_lines_currency_check",
                db::raw!("currency ~ '^[A-Z][A-Z][A-Z]$' AND currency <> 'EUR'"),
            );
            table.check(
                "bank_foreign_lines_amount_check",
                db::raw!("amount ~ '^-?(0|[1-9][0-9]{{0,17}})(\\.[0-9]{{0,8}}[1-9])?$' AND amount !~ '^-?0$'"),
            );
            table.check(
                "bank_foreign_lines_sealed_check",
                db::raw!(
                    "length(key) > 29 AND get_byte(key, 0) = 1 AND length(details) > 29 AND get_byte(details, 0) = 1"
                ),
            );
        })
        .await?;
    // The builder adds the unique key after the table, so the key to a line of the same table follows.
    tx.schema()
        .alter("bank_lines", |table| {
            table
                .foreign(["vereniging_id", "possible_duplicate_of"])
                .references("bank_lines", ["vereniging_id", "id"]);
        })
        .await?;
    // The schema builder has no trigger, row-level security or grant.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
