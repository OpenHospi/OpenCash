// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// A bank line is kept: it changes only by the four updates below, each of which leaves its account,
// statement, date and amount as they came.
const RULES: &str = "
CREATE OR REPLACE FUNCTION bank_lines_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF TG_OP = 'UPDATE'
        AND (NEW.id, NEW.vereniging_id, NEW.bank_account_id, NEW.bank_statement_id, NEW.booked_on, NEW.cents,
             NEW.possible_duplicate_of)
            IS NOT DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.bank_account_id, OLD.bank_statement_id,
             OLD.booked_on, OLD.cents, OLD.possible_duplicate_of) THEN
        -- The booking: the line gets its entry once.
        IF OLD.journal_entry_id IS NULL AND NEW.journal_entry_id IS NOT NULL
            AND (NEW.line_key, NEW.line_key_version, NEW.details, NEW.counterparty_index, NEW.duplicate)
                IS NOT DISTINCT FROM (OLD.line_key, OLD.line_key_version, OLD.details, OLD.counterparty_index,
                 OLD.duplicate) THEN
            RETURN NEW;
        END IF;
        -- The penningmeester decides once on a possible duplicate that waits.
        IF OLD.possible_duplicate_of IS NOT NULL AND OLD.duplicate IS NULL AND NEW.duplicate IS NOT NULL
            AND OLD.journal_entry_id IS NULL
            AND (NEW.line_key, NEW.line_key_version, NEW.details, NEW.counterparty_index, NEW.journal_entry_id)
                IS NOT DISTINCT FROM (OLD.line_key, OLD.line_key_version, OLD.details, OLD.counterparty_index,
                 OLD.journal_entry_id) THEN
            RETURN NEW;
        END IF;
        -- A line stored under key version 1 moves to version 2, with the key in its details.
        IF OLD.line_key_version = 1 AND NEW.line_key_version = 2
            AND (NEW.counterparty_index, NEW.journal_entry_id, NEW.duplicate)
                IS NOT DISTINCT FROM (OLD.counterparty_index, OLD.journal_entry_id, OLD.duplicate) THEN
            RETURN NEW;
        END IF;
        -- The rekey user rewrites the ciphertext and the blind indexes only.
        IF current_user = 'opencash_rekey'
            AND (NEW.line_key_version, NEW.journal_entry_id, NEW.duplicate)
                IS NOT DISTINCT FROM (OLD.line_key_version, OLD.journal_entry_id, OLD.duplicate) THEN
            RETURN NEW;
        END IF;
    END IF;
    RAISE EXCEPTION 'a bank line is kept, and gets its entry once'
        USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = 'bank_lines_kept';
END $$;
";

// A line read again whose key version 1 matches more than one line of its day: it is stored as a
// possible duplicate of the stored line, and the penningmeester confirms it as a duplicate, which
// takes it out of Te verwerken without an entry, or keeps it (docs/ARCHITECTURE.md 5, #564).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("bank_lines", |table| {
            table.foreign_id("possible_duplicate_of").nullable();
            table.text("duplicate").nullable();
            table
                .foreign(["vereniging_id", "possible_duplicate_of"])
                .references("bank_lines", ["vereniging_id", "id"]);
            table.check(
                "bank_lines_duplicate_check",
                db::raw!(
                    "duplicate IS NULL OR (duplicate IN ('confirmed', 'kept') AND possible_duplicate_of IS NOT NULL)"
                ),
            );
            table.check(
                "bank_lines_duplicate_unbooked_check",
                db::raw!("duplicate IS DISTINCT FROM 'confirmed' OR journal_entry_id IS NULL"),
            );
        })
        .await?;
    // The schema builder has no trigger.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
