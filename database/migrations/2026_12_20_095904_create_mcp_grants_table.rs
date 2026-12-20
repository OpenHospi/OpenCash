// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security. The token endpoint reaches no signed-in user and
// names only a code or token, so two definer functions find its vereniging by the hash.
// NOTE: PostgreSQL 18 documentation, CREATE FUNCTION (SECURITY DEFINER) and 5.9 "Row Security
// Policies".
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
    tx.query(RULES).unprepared().await?;

    Ok(())
}
