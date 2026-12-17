// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// The owner `opencash_owner` runs the migrations and owns every table, sequence and function; the
// app's user `opencash` reads and writes rows only, so it can neither disable a trigger nor drop a
// policy. The default privileges give every later table and sequence the same grants. A temporary
// table would shadow a public one in a trigger function's search path, so no user may create one.
// NOTE: OWASP ASVS 5.0 13.2.2 (least privilege towards the data layer); PostgreSQL 18
// documentation, ALTER TABLE and DROP POLICY (only the owner), ALTER DEFAULT PRIVILEGES, and "The
// Schema Search Path" (pg_temp is searched first unless named).
const GRANTS: &str = "
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO opencash;
GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO opencash;
ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO opencash;
ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT USAGE, SELECT ON SEQUENCES TO opencash;
REVOKE ALL ON migrations FROM opencash;
DO $$ BEGIN
    EXECUTE format('REVOKE TEMPORARY ON DATABASE %I FROM PUBLIC', current_database());
END $$;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The schema builder has no grants.
    tx.query(GRANTS).unprepared().await?;

    Ok(())
}
