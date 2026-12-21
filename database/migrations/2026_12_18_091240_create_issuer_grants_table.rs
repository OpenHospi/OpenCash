// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// Row-level security as on every tenant table. The scheduled check finds the verenigingen with a grant
// that is due, then checks each grant inside that vereniging's own scope; the function runs as its
// owner, whose policy shows every grant only while the function's own setting is on, and returns ids
// alone.
// NOTE: PostgreSQL 18 documentation, CREATE FUNCTION (SECURITY DEFINER) and 5.9 "Row Security
// Policies" (a policy applies only to the roles it names).
const RULES: &str = "
ALTER TABLE issuer_grants ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON issuer_grants USING (vereniging_id = current_vereniging());
CREATE POLICY check_due ON issuer_grants FOR SELECT TO opencash_owner
    USING (current_setting('opencash.issuer_grant_check', true) = 'on');

CREATE FUNCTION verenigingen_with_due_issuer_grants(checked_before timestamptz) RETURNS SETOF bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.issuer_grant_check', 'on', true);
    RETURN QUERY SELECT DISTINCT vereniging_id FROM issuer_grants WHERE checked_at < checked_before;
    PERFORM set_config('opencash.issuer_grant_check', '', true);
END $$;

REVOKE ALL ON FUNCTION verenigingen_with_due_issuer_grants(timestamptz) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION verenigingen_with_due_issuer_grants(timestamptz) TO opencash;
";

// The refresh token of a sign-in through the vereniging's issuer, kept while the sign-in or an MCP grant of
// the user may last, so OpenCash learns when the issuer stops admitting the member (#477).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("issuer_grants", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("user_id").references("users");
            // Encrypted under the vereniging's key as record `issuer_grants/<id>/refresh_token`.
            table.binary("refresh_token");
            table.timestamp_tz("checked_at").use_current();
            table.timestamp_tz("created_at").use_current();
            table.index(["vereniging_id", "checked_at"]);
            table.index(["user_id"]);
        })
        .await?;
    // The schema builder has no row-level security or function.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
