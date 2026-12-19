// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: docs/ARCHITECTURE.md 4.5 and the decision on #437: the reason a member gives for a late
// declaratie is part of what was handed in, so it never changes; only the rekey user rewrites its
// ciphertext under a new data key.
const RULES: &str = "
CREATE OR REPLACE FUNCTION declaraties_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF TG_OP = 'UPDATE' AND current_user = 'opencash_rekey'
        AND (NEW.id, NEW.vereniging_id, NEW.submitted_by, NEW.submitted_at, NEW.document_id, NEW.spent_on, NEW.cents,
             NEW.new_iban, NEW.status, NEW.kind, NEW.decided_by, NEW.decided_at, NEW.journal_entry_id,
             NEW.paid_entry_id, NEW.iban IS NULL, NEW.holder IS NULL, NEW.iban_index IS NULL, NEW.reason IS NULL,
             NEW.late_reason IS NULL)
            IS NOT DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.submitted_by, OLD.submitted_at, OLD.document_id,
             OLD.spent_on, OLD.cents, OLD.new_iban, OLD.status, OLD.kind, OLD.decided_by, OLD.decided_at,
             OLD.journal_entry_id, OLD.paid_entry_id, OLD.iban IS NULL, OLD.holder IS NULL, OLD.iban_index IS NULL,
             OLD.reason IS NULL, OLD.late_reason IS NULL) THEN
        RETURN NEW;
    END IF;
    IF TG_OP = 'DELETE'
        OR (NEW.id, NEW.vereniging_id, NEW.submitted_by, NEW.submitted_at, NEW.spent_on, NEW.cents, NEW.new_iban,
            NEW.late_reason)
            IS DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.submitted_by, OLD.submitted_at, OLD.spent_on, OLD.cents,
             OLD.new_iban, OLD.late_reason)
        -- A redaction of its entry's description, in the same transaction, takes it out here too, to a
        -- sealed [verwijderd].
        OR NOT (NEW.description = OLD.description
            OR OLD.journal_entry_id IS NOT NULL
                AND redacted(OLD.vereniging_id, OLD.journal_entry_id, NULL, 'description')
                AND sealed_redaction(NEW.description))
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

GRANT SELECT (late_reason), UPDATE (late_reason) ON declaraties TO opencash_rekey;
";

// The days after its expense within which a declaratie is on time, set by the penningmeester, and
// the reason a member gives for a late one, encrypted as record `declaraties/<id>/late_reason`.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("verenigingen", |table| {
            table.small_integer("declaratie_deadline_days").default(60);
            table.check(
                "verenigingen_declaratie_deadline_days_check",
                db::raw!("declaratie_deadline_days > 0"),
            );
        })
        .await?;
    tx.schema()
        .alter("declaraties", |table| {
            table.binary("late_reason").nullable();
            table.check(
                "declaraties_late_reason_encrypted_check",
                db::raw!("late_reason IS NULL OR length(late_reason) > 29 AND get_byte(late_reason, 0) = 1"),
            );
        })
        .await?;
    // The schema builder has no trigger or grant.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
