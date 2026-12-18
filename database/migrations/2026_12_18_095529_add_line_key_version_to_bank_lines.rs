// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// A new line names its key version itself, and the version is kept like the line key.
const RULES: &str = "
ALTER TABLE bank_lines ALTER COLUMN line_key_version DROP DEFAULT;
CREATE OR REPLACE FUNCTION bank_lines_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF TG_OP = 'UPDATE' AND OLD.journal_entry_id IS NULL AND NEW.journal_entry_id IS NOT NULL
        AND (NEW.id, NEW.vereniging_id, NEW.bank_account_id, NEW.bank_statement_id, NEW.line_key, NEW.line_key_version,
             NEW.booked_on, NEW.cents, NEW.details, NEW.counterparty_index)
            IS NOT DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.bank_account_id, OLD.bank_statement_id, OLD.line_key,
             OLD.line_key_version, OLD.booked_on, OLD.cents, OLD.details, OLD.counterparty_index) THEN
        RETURN NEW;
    END IF;
    IF TG_OP = 'UPDATE' AND current_user = 'opencash_rekey'
        AND (NEW.id, NEW.vereniging_id, NEW.bank_account_id, NEW.bank_statement_id, NEW.line_key_version, NEW.booked_on,
             NEW.cents, NEW.journal_entry_id)
            IS NOT DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.bank_account_id, OLD.bank_statement_id,
             OLD.line_key_version, OLD.booked_on, OLD.cents, OLD.journal_entry_id) THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION 'a bank line is kept, and gets its entry once'
        USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = 'bank_lines_kept';
END $$;
";

// The version of the derived line key a bank line was stored under (`opencash_bank::LINE_KEY_VERSION`).
// The lines stored before it carry version 1, which left a payment's additional text out of the key.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("bank_lines", |table| {
            table.small_integer("line_key_version").default(1);
            table.check(
                "bank_lines_line_key_version_check",
                db::raw!("line_key_version IN (1, 2)"),
            );
        })
        .await?;
    // The schema builder has no trigger.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
