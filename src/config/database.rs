// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only AND MIT

use laravel::config::database::{ConnectionConfig, Database};
use laravel::config::{self, Env};

// NOTE: PostgreSQL 18 documentation, 5.9 "Row Security Policies": a superuser or a role with
// BYPASSRLS skips every policy, so a connection as one is refused.
const REFUSE_BYPASSING_RLS: &str = "DO $$ BEGIN
    IF (SELECT rolsuper OR rolbypassrls FROM pg_roles WHERE rolname = current_user) THEN
        RAISE EXCEPTION 'the role % bypasses row-level security; connect as opencash (database/roles.sql)', current_user;
    END IF;
END $$";

#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);

    database
        .add_connection(
            "postgres",
            ConnectionConfig::new("postgres://opencash@127.0.0.1/opencash").initialize(REFUSE_BYPASSING_RLS),
        )
        .apply_env(env);

    database
}
