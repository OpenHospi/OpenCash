// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::app::Environment;
use laravel::config::database::{ConnectionConfig, Database, Source, SslMode};
use laravel::config::{self, Env};

// NOTE: PostgreSQL 18 documentation, 5.9 "Row Security Policies": a superuser or a role with
// BYPASSRLS skips every policy, so a connection as one is refused.
const REFUSE_BYPASSING_RLS: &str = "DO $$ BEGIN
    IF (SELECT rolsuper OR rolbypassrls FROM pg_roles WHERE rolname = current_user) THEN
        RAISE EXCEPTION 'the role % bypasses row-level security; connect as opencash (database/roles.sql)', current_user;
    END IF;
END $$";

/// The connection of the database cache store, the default connection's database in a pool of
/// its own, so a count written there outlives the request's transaction.
pub(super) const CACHE_CONNECTION: &str = "cache";

/// The cache pool's size unless `DB_CACHE_MAX_CONNECTIONS` sets one: a rate-limit count or a cache
/// read holds a connection for one short statement, so a few serve every request.
const CACHE_MAX_CONNECTIONS: u32 = 4;

#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);

    database
        .add_connection(
            "postgres",
            ConnectionConfig::new("postgres://opencash@127.0.0.1/opencash").initialize(REFUSE_BYPASSING_RLS),
        )
        .apply_env(env);
    // NOTE: laravel-rust 0.4 cache.md, "The database store": on the store's connection a cache write
    // joins the transaction, and a refused request rolls its transaction back, rate-limit counts too.
    let mut cache = database.connections[&database.default].clone();
    cache.max_connections = env.get("DB_CACHE_MAX_CONNECTIONS").unwrap_or(CACHE_MAX_CONNECTIONS);
    database.add_connection(CACHE_CONNECTION, cache);

    // NOTE: laravel-rust-database 0.4.0 `src/db/driver/tls.rs` accepts any server certificate for
    // `prefer` and `require`, so only `verify-full` checks whom the connection talks to.
    let local = env
        .get::<Environment>("APP_ENV")
        .is_some_and(|environment| environment.is_local());
    for (name, connection) in &database.connections {
        if let Source::Url(url) = &connection.source {
            assert!(
                local || verifies_the_server(url),
                "the database connection `{name}` must use sslmode=verify-full outside APP_ENV=local"
            );
        }
    }

    database
}

/// Reads the query of a PostgreSQL URL as the framework's driver does: the last `sslmode` wins,
/// and `sslrootcert=system` without one means `verify-full`.
fn verifies_the_server(url: &str) -> bool {
    let mut mode = None;
    let mut system_root = false;
    let query = url.split_once('?').map_or("", |(_, query)| query);
    for (key, value) in query.split('&').filter_map(|pair| pair.split_once('=')) {
        match key {
            "sslmode" | "ssl-mode" => mode = Some(value.parse::<SslMode>().ok()),
            "sslrootcert" => system_root = value == "system",
            _ => {}
        }
    }

    match mode {
        Some(mode) => mode == Some(SslMode::VerifyFull),
        None => system_root,
    }
}
