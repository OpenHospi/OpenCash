// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The chain lives in the database, so no write can skip it. Locking the vereniging's row
// serialises its writers into one chain; the unique seq refuses a fork if the lock is ever lost.
// Actor and subject carry no foreign key, so erasing a person or a row never touches the chain.
// NOTE: PostgreSQL 18 documentation, 9.5 (sha256) and 8.14 (jsonb keeps no input key order or
// white space). Nulls are stripped so a column added later leaves the older hashes valid.
const CHAIN: &str = "
CREATE FUNCTION audit_hash(previous bytea, record audit_records) RETURNS bytea LANGUAGE sql STABLE
    RETURN sha256(coalesce(previous, '') || convert_to(jsonb_strip_nulls(
        to_jsonb(record) - 'hash' || jsonb_build_object('at', extract(epoch FROM record.at))
    )::text, 'UTF8'));

-- It runs as the table owner, so the rekey user (database/roles.sql) needs no right on verenigingen,
-- and that user only records its own re-encryptions.
CREATE FUNCTION audit_records_chain() RETURNS trigger LANGUAGE plpgsql
    SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    previous audit_records;
BEGIN
    IF session_user = 'opencash_rekey' AND (NEW.actor_id IS NOT NULL
        OR NEW.action NOT IN ('entry_reencrypted', 'document_reencrypted', 'fields_reencrypted')) THEN
        RAISE EXCEPTION 'the rekey user records only its own re-encryptions'
            USING ERRCODE = 'insufficient_privilege';
    END IF;
    PERFORM FROM verenigingen WHERE id = NEW.vereniging_id FOR NO KEY UPDATE;
    SELECT * INTO previous FROM audit_records
        WHERE vereniging_id = NEW.vereniging_id ORDER BY seq DESC LIMIT 1;
    NEW.seq := coalesce(previous.seq, 0) + 1;
    NEW.hash := audit_hash(previous.hash, NEW);
    RETURN NEW;
END $$;
-- A definer function runs with its owner's rights, so nobody calls it; the trigger fires it
-- whatever the inserting user may execute (PostgreSQL 18 documentation, CREATE FUNCTION, \"Writing
-- SECURITY DEFINER Functions Safely\", and CREATE TRIGGER; OWASP ASVS 5.0 8.4.1).
REVOKE EXECUTE ON FUNCTION audit_records_chain() FROM PUBLIC;

CREATE FUNCTION audit_records_append_only() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    RAISE EXCEPTION 'audit records are append-only' USING ERRCODE = 'insufficient_privilege';
END $$;

CREATE TRIGGER chain BEFORE INSERT ON audit_records
    FOR EACH ROW EXECUTE FUNCTION audit_records_chain();
CREATE TRIGGER append_only BEFORE UPDATE OR DELETE OR TRUNCATE ON audit_records
    FOR EACH STATEMENT EXECUTE FUNCTION audit_records_append_only();

ALTER TABLE audit_records ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON audit_records USING (vereniging_id = current_vereniging());
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("audit_records", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.big_integer("seq");
            table.timestamp_tz("at").use_current();
            table.big_integer("actor_id").nullable();
            table.text("action");
            table.big_integer("subject_id");
            table.binary("hash");
            table.text("source").nullable();
            // The MCP grant a change came through; its foreign key is added with mcp_grants.
            table.big_integer("mcp_grant_id").nullable();
            table.unique(["vereniging_id", "seq"]);
        })
        .await?;
    // The schema builder has no trigger or row-level security.
    tx.query(CHAIN).unprepared().await?;

    Ok(())
}
