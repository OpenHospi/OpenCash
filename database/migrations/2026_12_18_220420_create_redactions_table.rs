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
