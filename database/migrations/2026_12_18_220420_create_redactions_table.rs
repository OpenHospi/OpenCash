// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: AVG art. 17 lid 1 and verwerkersovereenkomst art. 7: a personal-data item goes while the
// booking stays. A posted entry or linked document changes only in the text a redaction of the same
// transaction names, to a sealed value of twelve bytes, and a redaction is never changed or removed.
const RULES: &str = "
-- The database cannot open a sealed value, so it checks the form of a sealed [verwijderd]: version 1
-- (AES-256-GCM), a 12-byte nonce, the 12 bytes of the text and a 16-byte tag.
CREATE FUNCTION sealed_redaction(value bytea) RETURNS boolean
    LANGUAGE sql IMMUTABLE SET search_path = public, pg_temp
    RETURN octet_length(value) = 41 AND get_byte(value, 0) = 1;

CREATE FUNCTION redacted(v bigint, entry bigint, document bigint, item text) RETURNS boolean
    LANGUAGE sql STABLE SET search_path = public, pg_temp
    RETURN EXISTS (SELECT FROM redactions r
                    WHERE r.vereniging_id = v AND r.journal_entry_id = entry
                      AND r.document_id IS NOT DISTINCT FROM document AND r.part = item
                      AND r.txid = txid_current());

CREATE OR REPLACE FUNCTION journal_entry_reencrypted() RETURNS trigger LANGUAGE plpgsql
    SET search_path = public, pg_temp AS $$
DECLARE
    kept journal_entries := NEW;
BEGIN
    kept.description := OLD.description;
    kept.reason := OLD.reason;
    IF kept IS DISTINCT FROM OLD OR (NEW.reason IS NULL) <> (OLD.reason IS NULL) THEN
        NULL;
    ELSIF current_user = 'opencash_rekey' THEN
        RETURN NEW;
    ELSIF (NEW.description = OLD.description
            OR redacted(OLD.vereniging_id, OLD.id, NULL, 'description') AND sealed_redaction(NEW.description))
        AND (NEW.reason IS NOT DISTINCT FROM OLD.reason
            OR redacted(OLD.vereniging_id, OLD.id, NULL, 'reason') AND sealed_redaction(NEW.reason)) THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION '% are posted and never change; post a correction', TG_TABLE_NAME
        USING ERRCODE = 'integrity_constraint_violation';
END $$;

CREATE OR REPLACE FUNCTION documents_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF TG_OP = 'UPDATE'
        AND to_jsonb(NEW) - 'current_until' - 'current_open' = to_jsonb(OLD) - 'current_until' - 'current_open' THEN
        RETURN NEW;
    END IF;
    -- A replacement of the data key re-encrypts the name and counterparty, as the rekey user only.
    IF TG_OP = 'UPDATE' AND current_user = 'opencash_rekey'
        AND (NEW.id, NEW.vereniging_id, NEW.uploaded_by, NEW.uploaded_at, NEW.pages, NEW.file_pages, NEW.journal_entry_id, NEW.cents,
             NEW.dated_on)
            IS NOT DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.uploaded_by, OLD.uploaded_at, OLD.pages, OLD.file_pages,
             OLD.journal_entry_id, OLD.cents, OLD.dated_on) THEN
        RETURN NEW;
    END IF;
    -- A redaction of the same transaction takes the name or counterparty out of a linked document.
    IF TG_OP = 'UPDATE' AND current_user <> 'opencash_rekey' AND OLD.journal_entry_id IS NOT NULL
        AND to_jsonb(NEW) - 'name' - 'counterparty' = to_jsonb(OLD) - 'name' - 'counterparty'
        AND (NEW.counterparty IS NULL) = (OLD.counterparty IS NULL)
        AND (NEW.name = OLD.name
             OR redacted(OLD.vereniging_id, OLD.journal_entry_id, OLD.id, 'name') AND sealed_redaction(NEW.name))
        AND (NEW.counterparty IS NOT DISTINCT FROM OLD.counterparty
             OR redacted(OLD.vereniging_id, OLD.journal_entry_id, OLD.id, 'counterparty')
                AND sealed_redaction(NEW.counterparty)) THEN
        RETURN NEW;
    END IF;
    IF TG_OP = 'UPDATE' AND OLD.journal_entry_id IS NULL AND NEW.journal_entry_id IS NOT NULL
        AND (NEW.id, NEW.vereniging_id, NEW.uploaded_by, NEW.uploaded_at, NEW.name, NEW.pages, NEW.file_pages, NEW.cents, NEW.dated_on,
             NEW.counterparty)
            IS NOT DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.uploaded_by, OLD.uploaded_at, OLD.name, OLD.pages, OLD.file_pages,
             OLD.cents, OLD.dated_on, OLD.counterparty) THEN
        RETURN NEW;
    END IF;
    IF TG_OP = 'UPDATE' AND OLD.journal_entry_id IS NULL AND NEW.journal_entry_id IS NULL
        AND (NEW.id, NEW.vereniging_id, NEW.uploaded_by, NEW.uploaded_at, NEW.name, NEW.pages, NEW.file_pages)
            IS NOT DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.uploaded_by, OLD.uploaded_at, OLD.name, OLD.pages, OLD.file_pages) THEN
        RETURN NEW;
    END IF;
    IF TG_OP = 'DELETE' AND OLD.journal_entry_id IS NULL THEN
        RETURN OLD;
    END IF;
    RAISE EXCEPTION 'a document is only linked once, and a linked document is kept'
        USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = 'documents_kept';
END $$;

CREATE FUNCTION redactions_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    RAISE EXCEPTION 'a redaction is kept with its entry' USING ERRCODE = 'integrity_constraint_violation';
END $$;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON redactions
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION redactions_kept();
CREATE TRIGGER kept_whole BEFORE TRUNCATE ON redactions
    FOR EACH STATEMENT EXECUTE FUNCTION redactions_kept();

ALTER TABLE redactions ADD CONSTRAINT redactions_once
    UNIQUE NULLS NOT DISTINCT (vereniging_id, journal_entry_id, document_id, part, page);
ALTER TABLE redactions ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON redactions USING (vereniging_id = current_vereniging());
";

// A redaction names the item of a posted entry or linked document that was taken out, and why;
// never what it held.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("redactions", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("journal_entry_id");
            table.foreign_id("document_id").nullable();
            table.text("part");
            table.small_integer("page").nullable();
            table.text("ground");
            table.foreign_id("redacted_by");
            table.timestamp_tz("redacted_at").use_current();
            // The transaction that wrote it, the only one that may change the item it names.
            table.big_integer("txid").default(db::raw!("txid_current()"));
            table.index(["vereniging_id", "journal_entry_id"]);
            table
                .foreign(["vereniging_id", "journal_entry_id"])
                .references("journal_entries", ["vereniging_id", "id"])
                .cascade_on_delete();
            table
                .foreign(["vereniging_id", "document_id"])
                .references("documents", ["vereniging_id", "id"])
                .cascade_on_delete();
            table
                .foreign(["vereniging_id", "redacted_by"])
                .references("users", ["vereniging_id", "id"]);
            table.check(
                "redactions_part_check",
                db::raw!(
                    "part IN ('description', 'reason', 'name', 'counterparty', 'page')
                     AND (part IN ('name', 'counterparty', 'page')) = (document_id IS NOT NULL)
                     AND (part = 'page') = (page IS NOT NULL)"
                ),
            );
            table.check(
                "redactions_ground_check",
                db::raw!("ground IN ('wet', 'rechter', 'autoriteit_persoonsgegevens', 'niet_nodig')"),
            );
        })
        .await?;
    // The schema builder has no trigger, row-level security or NULLS NOT DISTINCT.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
