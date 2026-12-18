// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: docs/ARCHITECTURE.md 4.5 (owner, 2026-12-15 and 2026-12-16): a declaratie is decided once,
// by someone other than its submitter, and what the submitter handed in never changes. Only a
// rejected declaratie loses its receipt and IBAN, which the retention schedule removes; the
// decision stays. A data key replacement rewrites the ciphertext columns, which stay free.
const RULES: &str = "
CREATE FUNCTION declaraties_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF TG_OP = 'DELETE'
        OR (NEW.id, NEW.vereniging_id, NEW.submitted_by, NEW.submitted_at, NEW.spent_on, NEW.cents, NEW.new_iban)
            IS DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.submitted_by, OLD.submitted_at, OLD.spent_on, OLD.cents,
             OLD.new_iban)
        OR (NEW.status <> OLD.status AND NOT (OLD.status = 'ingediend' AND NEW.status IN ('goedgekeurd', 'afgewezen')
            OR OLD.status = 'goedgekeurd' AND NEW.status = 'uitbetaald'))
        OR (OLD.status <> 'ingediend'
            AND (NEW.decided_by, NEW.decided_at, NEW.kind, NEW.journal_entry_id)
                IS DISTINCT FROM (OLD.decided_by, OLD.decided_at, OLD.kind, OLD.journal_entry_id))
        OR (OLD.paid_entry_id IS NOT NULL AND NEW.paid_entry_id IS DISTINCT FROM OLD.paid_entry_id)
        OR (NEW.document_id IS NOT NULL AND NEW.document_id IS DISTINCT FROM OLD.document_id)
        OR ((NEW.document_id IS NULL AND OLD.document_id IS NOT NULL OR NEW.iban IS NULL AND OLD.iban IS NOT NULL)
            AND NEW.status <> 'afgewezen') THEN
        RAISE EXCEPTION 'a declaratie is decided once, and what was handed in is kept'
            USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = 'declaraties_kept';
    END IF;

    RETURN NEW;
END $$;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON declaraties
    FOR EACH ROW EXECUTE FUNCTION declaraties_kept();
CREATE FUNCTION declaraties_not_truncated() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    RAISE EXCEPTION 'declaraties are kept' USING ERRCODE = 'integrity_constraint_violation';
END $$;
CREATE TRIGGER kept_whole BEFORE TRUNCATE ON declaraties
    FOR EACH STATEMENT EXECUTE FUNCTION declaraties_not_truncated();

ALTER TABLE declaraties ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON declaraties USING (vereniging_id = current_vereniging());
";

// A declaratie: the receipt, the date, the amount, the description and the IBAN with its holder
// that a member hands in, and the penningmeester's decision. The description, IBAN, holder and
// reason are encrypted under the vereniging's key; the blind index finds the IBAN by exact match.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("declaraties", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("submitted_by");
            table.timestamp_tz("submitted_at").use_current();
            // The receipt or invoice; gone only from a rejected declaratie after its retention.
            table.foreign_id("document_id").nullable();
            // The date of the expense.
            table.date("spent_on");
            table.big_integer("cents");
            // Encrypted as records `declaraties/<id>/<column>`.
            table.binary("description");
            table.binary("iban").nullable();
            table.binary("holder").nullable();
            // The blind index of the IBAN, under the field of a bank line's counterparty IBAN, so
            // the repayment's bank line finds its declaratie.
            table.binary("iban_index").nullable();
            // The submitter used the IBAN for no declaratie before.
            table.boolean("new_iban");
            table.text("status").default("ingediend");
            // A purchase for the vereniging, or the volunteer's own costs (reiskosten).
            table.text("kind").nullable();
            table.foreign_id("decided_by").nullable();
            table.timestamp_tz("decided_at").nullable();
            // Why it was rejected.
            table.binary("reason").nullable();
            // The entry of the approval, and the entry of the bank line that paid it.
            table.foreign_id("journal_entry_id").nullable();
            table.foreign_id("paid_entry_id").nullable();
            table.unique(["vereniging_id", "id"]);
            table.unique(["vereniging_id", "document_id"]);
            table.unique(["vereniging_id", "journal_entry_id"]);
            table.unique(["vereniging_id", "paid_entry_id"]);
            table.index(["vereniging_id", "submitted_by", "status"]);
            table.index(["vereniging_id", "status", "iban_index"]);
            table
                .foreign(["vereniging_id", "submitted_by"])
                .references("users", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "decided_by"])
                .references("users", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "document_id"])
                .references("documents", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "journal_entry_id"])
                .references("journal_entries", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "paid_entry_id"])
                .references("journal_entries", ["vereniging_id", "id"]);
            table.check("declaraties_cents_check", db::raw!("cents > 0"));
            table.check(
                "declaraties_status_check",
                db::raw!("status IN ('ingediend', 'goedgekeurd', 'afgewezen', 'uitbetaald')"),
            );
            table.check(
                "declaraties_kind_check",
                db::raw!("kind IN ('aankoop', 'eigen_kosten')"),
            );
            table.check(
                "declaraties_encrypted_check",
                db::raw!(
                    "length(description) > 29 AND get_byte(description, 0) = 1
                     AND (iban IS NULL OR length(iban) > 29 AND get_byte(iban, 0) = 1)"
                ),
            );
            table.check(
                "declaraties_receipt_check",
                db::raw!(
                    "(document_id IS NOT NULL AND iban IS NOT NULL AND holder IS NOT NULL) OR status = 'afgewezen'"
                ),
            );
            // NOTE: docs/ARCHITECTURE.md 4.5: a declaratie of the penningmeester is approved by a
            // second person, so nobody decides on their own.
            table.check(
                "declaraties_decided_check",
                db::raw!(
                    "(status = 'ingediend') = (decided_by IS NULL)
                     AND (decided_by IS NULL) = (decided_at IS NULL)
                     AND decided_by IS DISTINCT FROM submitted_by"
                ),
            );
            table.check(
                "declaraties_booked_check",
                db::raw!(
                    "(status IN ('goedgekeurd', 'uitbetaald')) = (journal_entry_id IS NOT NULL AND kind IS NOT NULL)
                     AND (status = 'afgewezen') = (reason IS NOT NULL)
                     AND (status = 'uitbetaald') = (paid_entry_id IS NOT NULL)"
                ),
            );
        })
        .await?;
    // The schema builder has no trigger or row-level security.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
