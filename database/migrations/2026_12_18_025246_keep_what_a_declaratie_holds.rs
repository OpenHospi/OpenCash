// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// NOTE: docs/ARCHITECTURE.md 4.5 and AVG art. 5 lid 1 onder e: what a member handed in and the
// reason of a rejection never change but by a redaction of its entry (`redacted`, defined with the
// redactions table); a rejected declaratie loses receipt, IBAN, holder and index together.
const RULES: &str = "
CREATE OR REPLACE FUNCTION declaraties_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF TG_OP = 'UPDATE' AND current_user = 'opencash_rekey'
        AND (NEW.id, NEW.vereniging_id, NEW.submitted_by, NEW.submitted_at, NEW.document_id, NEW.spent_on, NEW.cents,
             NEW.new_iban, NEW.status, NEW.kind, NEW.decided_by, NEW.decided_at, NEW.journal_entry_id,
             NEW.paid_entry_id, NEW.iban IS NULL, NEW.holder IS NULL, NEW.iban_index IS NULL, NEW.reason IS NULL)
            IS NOT DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.submitted_by, OLD.submitted_at, OLD.document_id,
             OLD.spent_on, OLD.cents, OLD.new_iban, OLD.status, OLD.kind, OLD.decided_by, OLD.decided_at,
             OLD.journal_entry_id, OLD.paid_entry_id, OLD.iban IS NULL, OLD.holder IS NULL, OLD.iban_index IS NULL,
             OLD.reason IS NULL) THEN
        RETURN NEW;
    END IF;
    IF TG_OP = 'DELETE'
        OR (NEW.id, NEW.vereniging_id, NEW.submitted_by, NEW.submitted_at, NEW.spent_on, NEW.cents, NEW.new_iban)
            IS DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.submitted_by, OLD.submitted_at, OLD.spent_on, OLD.cents,
             OLD.new_iban)
        -- A redaction of its entry's description, in the same transaction, takes it out here too.
        OR NOT (NEW.description = OLD.description
            OR OLD.journal_entry_id IS NOT NULL
                AND redacted(OLD.vereniging_id, OLD.journal_entry_id, NULL, 'description'))
        OR (NEW.status <> OLD.status AND NOT (OLD.status = 'ingediend' AND NEW.status IN ('goedgekeurd', 'afgewezen')
            OR OLD.status = 'goedgekeurd' AND NEW.status = 'uitbetaald'))
        OR (OLD.status <> 'ingediend'
            AND (NEW.decided_by, NEW.decided_at, NEW.kind, NEW.journal_entry_id, NEW.reason)
                IS DISTINCT FROM (OLD.decided_by, OLD.decided_at, OLD.kind, OLD.journal_entry_id, OLD.reason))
        OR (OLD.paid_entry_id IS NOT NULL AND NEW.paid_entry_id IS DISTINCT FROM OLD.paid_entry_id)
        OR ((NEW.document_id, NEW.iban, NEW.holder, NEW.iban_index)
                IS DISTINCT FROM (OLD.document_id, OLD.iban, OLD.holder, OLD.iban_index)
            AND NOT (OLD.status = 'afgewezen' AND NEW.status = 'afgewezen' AND NEW.document_id IS NULL
                AND NEW.iban IS NULL AND NEW.holder IS NULL AND NEW.iban_index IS NULL)) THEN
        RAISE EXCEPTION 'a declaratie is decided once, and what was handed in is kept'
            USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = 'declaraties_kept';
    END IF;

    RETURN NEW;
END $$;

GRANT SELECT (id, vereniging_id, description, iban, holder, iban_index, reason),
    UPDATE (description, iban, holder, iban_index, reason) ON declaraties TO opencash_rekey;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The schema builder has no trigger or grant.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
