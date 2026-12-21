// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security. The token endpoint reaches no signed-in user and
// names only a code or token, so two definer functions find its vereniging by the hash.
// NOTE: PostgreSQL 18 documentation, CREATE FUNCTION (SECURITY DEFINER) and 5.9 "Row Security
// Policies".
// Whatever ends a user's sessions (a role change or revoked role, a passkey reset, "Overal
// uitloggen", the end of the account) ends the user's grants in the same transaction, through the
// trigger on `users.sessions_ended_at` (docs/ARCHITECTURE.md 4.15; ASVS 5.0 7.4.1).
const RULES: &str = "
ALTER TABLE mcp_grants ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON mcp_grants USING (vereniging_id = current_vereniging());
CREATE POLICY mcp_lookup ON mcp_grants FOR SELECT TO opencash_owner
    USING (current_setting('opencash.mcp_lookup', true) = 'on');
ALTER TABLE mcp_tokens ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON mcp_tokens USING (vereniging_id = current_vereniging());
CREATE POLICY mcp_lookup ON mcp_tokens FOR SELECT TO opencash_owner
    USING (current_setting('opencash.mcp_lookup', true) = 'on');

CREATE FUNCTION mcp_code_vereniging(code bytea) RETURNS bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    found bigint;
BEGIN
    PERFORM set_config('opencash.mcp_lookup', 'on', true);
    SELECT vereniging_id INTO found FROM mcp_grants WHERE code_hash = code;
    PERFORM set_config('opencash.mcp_lookup', '', true);
    RETURN found;
END $$;
REVOKE ALL ON FUNCTION mcp_code_vereniging(bytea) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION mcp_code_vereniging(bytea) TO opencash;

CREATE FUNCTION mcp_token_vereniging(token bytea) RETURNS bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    found bigint;
BEGIN
    PERFORM set_config('opencash.mcp_lookup', 'on', true);
    SELECT vereniging_id INTO found FROM mcp_tokens WHERE token_hash = token;
    PERFORM set_config('opencash.mcp_lookup', '', true);
    RETURN found;
END $$;
REVOKE ALL ON FUNCTION mcp_token_vereniging(bytea) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION mcp_token_vereniging(bytea) TO opencash;

CREATE FUNCTION mcp_end_user_grants() RETURNS trigger
    LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    UPDATE mcp_tokens t SET revoked_at = NEW.sessions_ended_at
      FROM mcp_grants g
     WHERE t.grant_id = g.id AND g.vereniging_id = NEW.vereniging_id AND g.user_id = NEW.id
       AND t.revoked_at IS NULL;
    UPDATE mcp_grants SET revoked_at = NEW.sessions_ended_at
     WHERE vereniging_id = NEW.vereniging_id AND user_id = NEW.id AND revoked_at IS NULL;
    RETURN NULL;
END $$;
ALTER TABLE mcp_writes ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON mcp_writes USING (vereniging_id = current_vereniging());
CREATE POLICY mcp_prune ON mcp_writes TO opencash_owner
    USING (current_setting('opencash.mcp_prune', true) = 'on');

-- A write older than the grant's absolute lifetime belongs to an ended grant, which no client can
-- retry; the scheduler deletes it for every vereniging.
CREATE FUNCTION prune_mcp_writes(created_before timestamptz) RETURNS bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    pruned bigint;
BEGIN
    IF created_before IS NULL OR NOT isfinite(created_before) THEN
        RAISE EXCEPTION 'the cutoff % is no finite moment', created_before
            USING ERRCODE = 'invalid_parameter_value';
    END IF;
    PERFORM set_config('opencash.mcp_prune', 'on', true);
    DELETE FROM mcp_writes WHERE created_at < created_before;
    GET DIAGNOSTICS pruned = ROW_COUNT;
    PERFORM set_config('opencash.mcp_prune', '', true);
    RETURN pruned;
END $$;
REVOKE ALL ON FUNCTION prune_mcp_writes(timestamptz) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION prune_mcp_writes(timestamptz) TO opencash;
ALTER TABLE journal_entries ADD FOREIGN KEY (mcp_grant_id) REFERENCES mcp_grants;
ALTER TABLE audit_records ADD FOREIGN KEY (mcp_grant_id) REFERENCES mcp_grants;

CREATE TRIGGER mcp_end_user_grants AFTER UPDATE OF sessions_ended_at ON users
    FOR EACH ROW WHEN (NEW.sessions_ended_at IS DISTINCT FROM OLD.sessions_ended_at
                       AND NEW.sessions_ended_at IS NOT NULL)
    EXECUTE FUNCTION mcp_end_user_grants();
";

const SCOPES: &str = "scopes ~ '^(declaraties|boekhouding:lezen|boekhouding:schrijven)( (declaraties|boekhouding:lezen|boekhouding:schrijven))*$'";

// The grants a user gives an MCP client (docs/ARCHITECTURE.md 4.15), each with its one
// authorization code, and the access and refresh tokens issued under it. Codes and tokens are
// stored as SHA-256 only; the client's URL and name are encrypted under the vereniging's key.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("mcp_grants", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("user_id").references("users");
            table.text("client_index");
            table.binary("client_id");
            table.binary("client_name");
            table.binary("redirect_uri_hash");
            table.text("code_challenge");
            table.binary("code_hash");
            table.timestamp_tz("code_expires_at");
            table.timestamp_tz("code_used_at").nullable();
            table.text("scopes");
            table.text("resource");
            table.timestamp_tz("created_at").use_current();
            table.timestamp_tz("connected_at").nullable();
            table.timestamp_tz("ends_at").nullable();
            table.timestamp_tz("revoked_at").nullable();
            table.unique(["code_hash"]);
            table.index(["vereniging_id", "user_id"]);
            table.check("mcp_grants_code_hash_check", db::raw!("length(code_hash) = 32"));
            table.check(
                "mcp_grants_redirect_uri_hash_check",
                db::raw!("length(redirect_uri_hash) = 32"),
            );
            // NOTE: RFC 7636 4.2: an S256 challenge is the base64url of 32 bytes, 43 characters.
            table.check(
                "mcp_grants_code_challenge_check",
                db::raw!("code_challenge ~ '^[A-Za-z0-9_-]{{43}}$'"),
            );
            table.check("mcp_grants_scopes_check", db::raw!(SCOPES));
            table.check(
                "mcp_grants_connected_check",
                db::raw!(
                    "(connected_at IS NULL) = (ends_at IS NULL) AND (connected_at IS NULL OR code_used_at IS NOT NULL)"
                ),
            );
        })
        .await?;
    tx.schema()
        .create("mcp_tokens", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("grant_id").references("mcp_grants");
            table.text("kind");
            table.binary("token_hash");
            table.text("scopes");
            table.timestamp_tz("created_at").use_current();
            table.timestamp_tz("expires_at");
            table.timestamp_tz("used_at").nullable();
            table.timestamp_tz("revoked_at").nullable();
            table.unique(["token_hash"]);
            table.index(["vereniging_id", "grant_id"]);
            table.check("mcp_tokens_kind_check", db::raw!("kind IN ('access', 'refresh')"));
            table.check("mcp_tokens_token_hash_check", db::raw!("length(token_hash) = 32"));
            table.check("mcp_tokens_scopes_check", db::raw!(SCOPES));
            table.check("mcp_tokens_used_check", db::raw!("used_at IS NULL OR kind = 'refresh'"));
        })
        .await?;
    // NOTE: MCP 2026-07-28 `server/tools.mdx`: a client may retry a call; a write tool keeps the
    // SHA-256 of its key per grant with that of its arguments, so a retried write answers what the
    // first did and books once, and a key reused for other arguments is refused (ASVS 5.0 2.3.3).
    tx.schema()
        .create("mcp_writes", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("grant_id").references("mcp_grants");
            table.binary("key_hash");
            table.text("tool");
            table.binary("arguments_hash");
            table.jsonb("result").nullable();
            table.timestamp_tz("created_at").use_current();
            table.unique(["grant_id", "key_hash"]);
            table.check("mcp_writes_key_hash_check", db::raw!("octet_length(key_hash) = 32"));
            table.check(
                "mcp_writes_arguments_hash_check",
                db::raw!("octet_length(arguments_hash) = 32"),
            );
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
