// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: BW 2:10 lid 3 and AWR art. 52 lid 4: the vereniging keeps its source documents, so a
// document linked to a posted entry is never unlinked or deleted by a user; only the retention
// schedule and the exit flow remove one (docs/ARCHITECTURE.md 4.10 and 4.11). A document without
// an entry may be linked once, and until then its uploader's amount, date and counterparty change.
// Until when it is current ("Actueel tot") changes on any document; the retention term starts once
// it is no longer current (Belastingdienst, "Hoelang moet u gegevens bewaren?"). Its stored size
// changes on any document, as a redaction blanks a page.
const RULES: &str = "
CREATE FUNCTION documents_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF TG_OP = 'UPDATE' AND to_jsonb(NEW) - 'current_until' - 'current_open' - 'stored_bytes'
                            = to_jsonb(OLD) - 'current_until' - 'current_open' - 'stored_bytes' THEN
        RETURN NEW;
    END IF;
    -- A replacement of the data key re-encrypts the name, counterparty and invoice key, as the rekey user only.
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
             NEW.counterparty, NEW.invoice_key, NEW.invoice_key_index)
            IS NOT DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.uploaded_by, OLD.uploaded_at, OLD.name, OLD.pages, OLD.file_pages,
             OLD.cents, OLD.dated_on, OLD.counterparty, OLD.invoice_key, OLD.invoice_key_index) THEN
        RETURN NEW;
    END IF;
    IF TG_OP = 'UPDATE' AND OLD.journal_entry_id IS NULL AND NEW.journal_entry_id IS NULL
        AND (NEW.id, NEW.vereniging_id, NEW.uploaded_by, NEW.uploaded_at, NEW.name, NEW.pages, NEW.file_pages)
            IS NOT DISTINCT FROM (OLD.id, OLD.vereniging_id, OLD.uploaded_by, OLD.uploaded_at, OLD.name, OLD.pages, OLD.file_pages)
        AND (current_user = 'opencash_rekey' OR (NEW.invoice_key, NEW.invoice_key_index)
            IS NOT DISTINCT FROM (OLD.invoice_key, OLD.invoice_key_index)) THEN
        RETURN NEW;
    END IF;
    IF TG_OP = 'DELETE' AND OLD.journal_entry_id IS NULL THEN
        RETURN OLD;
    END IF;
    RAISE EXCEPTION 'a document is only linked once, and a linked document is kept'
        USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = 'documents_kept';
END $$;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON documents
    FOR EACH ROW WHEN (NOT retention_erasing()) EXECUTE FUNCTION documents_kept();
CREATE FUNCTION documents_not_truncated() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    RAISE EXCEPTION 'documents are kept' USING ERRCODE = 'integrity_constraint_violation';
END $$;
CREATE TRIGGER kept_whole BEFORE TRUNCATE ON documents
    FOR EACH STATEMENT EXECUTE FUNCTION documents_not_truncated();

ALTER TABLE documents ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON documents USING (vereniging_id = current_vereniging());
";

// A document is a receipt, invoice or statement; its file and its preview pages are encrypted under
// the vereniging's key before they reach the file storage, which holds them by id.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("documents", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("uploaded_by");
            table.timestamp_tz("uploaded_at").use_current();
            // The file name the uploader gave, encrypted as record `documents/<id>/name`.
            table.binary("name");
            // The number of preview images: one for a photo, one per page shown of a PDF.
            table.small_integer("pages");
            // The pages of the file: those of a PDF, shown or not; one for a photo.
            table.small_integer("file_pages");
            table.foreign_id("journal_entry_id").nullable();
            // What the uploader typed of a document still to link, to propose a bank line: the
            // amount in cents, the date and the counterparty, encrypted as `documents/<id>/counterparty`.
            table.big_integer("cents").nullable();
            table.date("dated_on").nullable();
            table.binary("counterparty").nullable();
            // The last day the document is current, or that it still runs; neither for most.
            table.date("current_until").nullable();
            table.boolean("current_open").default(false);
            // A received e-invoice: its seller and number, encrypted as `documents/<id>/invoice_key`,
            // and their blind index, unique per vereniging so the same invoice is kept once.
            table.binary("invoice_key").nullable();
            table.binary("invoice_key_index").nullable();
            // The bytes its file and preview pages take in the file storage, encrypted, as the disk
            // and the backups hold them; the admin dashboard reads only this and the count.
            table.big_integer("stored_bytes");
            table.unique(["vereniging_id", "id"]);
            table.unique(["vereniging_id", "invoice_key_index"]);
            table.index(["vereniging_id", "journal_entry_id"]);
            table
                .foreign(["vereniging_id", "uploaded_by"])
                .references("users", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "journal_entry_id"])
                .references("journal_entries", ["vereniging_id", "id"]);
            table.check(
                "documents_name_check",
                db::raw!("length(name) > 29 AND get_byte(name, 0) = 1"),
            );
            // An e-invoice without an embedded PDF has no page to show.
            table.check(
                "documents_pages_check",
                db::raw!("pages BETWEEN 1 AND 20 OR pages = 0 AND invoice_key IS NOT NULL"),
            );
            table.check(
                "documents_invoice_key_check",
                db::raw!(
                    "(invoice_key IS NULL) = (invoice_key_index IS NULL) AND (length(invoice_key) > 29 AND get_byte(invoice_key, 0) = 1)"
                ),
            );
            table.check(
                "documents_current_check",
                db::raw!("NOT (current_open AND current_until IS NOT NULL)"),
            );
            table.check("documents_file_pages_check", db::raw!("file_pages >= pages"));
            table.check("documents_cents_check", db::raw!("cents > 0"));
            table.check("documents_stored_bytes_check", db::raw!("stored_bytes > 0"));
            table.check(
                "documents_counterparty_check",
                db::raw!("length(counterparty) > 29 AND get_byte(counterparty, 0) = 1"),
            );
        })
        .await?;
    // The schema builder has no trigger or row-level security.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
