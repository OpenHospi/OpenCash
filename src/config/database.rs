// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::app::Environment;
use laravel::config::database::{ConnectionConfig, Database, Host, Source, SslMode};
use laravel::config::{self, Env};

// NOTE: PostgreSQL 18 documentation, 5.9 "Row Security Policies": a superuser or a role with
// BYPASSRLS skips every policy, so a connection as one is refused.
const REFUSE_BYPASSING_RLS: &str = "DO $$ BEGIN
    IF (SELECT rolsuper OR rolbypassrls FROM pg_roles WHERE rolname = current_user) THEN
        RAISE EXCEPTION 'the role % bypasses row-level security; connect as a role of database/roles.sql', current_user;
    END IF;
END $$";

// NOTE: OWASP ASVS 5.0 13.2.2: the app's own connections refuse the user that owns the schema, so a
// misplaced owner URL stops the app instead of putting the triggers and policies in its reach.
const REFUSE_THE_OWNER: &str = "DO $$ BEGIN
    IF pg_has_role(current_user, 'opencash_owner', 'MEMBER')
        OR EXISTS (SELECT FROM pg_database d JOIN pg_roles r ON r.oid = d.datdba
                   WHERE d.datname = current_database() AND r.rolname = current_user) THEN
        RAISE EXCEPTION 'the role % may change the schema; the app connects as opencash', current_user;
    END IF;
END $$";

/// The connection of the database cache store, the default connection's database in a pool of
/// its own, so a count written there outlives the request's transaction.
pub(super) const CACHE_CONNECTION: &str = "cache";

/// The connection of the job that re-encrypts posted entries and linked documents under a new data
/// key, as the database user `opencash_rekey`, the only one their triggers let rewrite ciphertext.
pub const REKEY_CONNECTION: &str = "rekey";

/// The database user of [`REKEY_CONNECTION`] (`database/roles.sql`).
const REKEY_USER: &str = "opencash_rekey";

/// The connection of the admin dashboard, as the database user `opencash_admin`, which reads the
/// metadata views and writes the admin audit log and nothing else.
pub const ADMIN_CONNECTION: &str = "admin";

/// The database user of [`ADMIN_CONNECTION`] (`database/roles.sql`).
const ADMIN_USER: &str = "opencash_admin";

// NOTE: OWASP ASVS 5.0 13.2.2: a misplaced DB_ADMIN_URL that names another user would give
// the dashboard that user's rights, so the admin pool refuses any user but its own.
const REFUSE_ANOTHER_USER: &str = "DO $$ BEGIN
    IF current_user <> 'opencash_admin' THEN
        RAISE EXCEPTION 'the admin connection connects as opencash_admin, not %', current_user;
    END IF;
END $$";

/// The connection `migrate --database migrations` runs on, as the database user that owns the
/// schema; the app's own user reads and writes rows only.
pub const MIGRATIONS_CONNECTION: &str = "migrations";

/// The database user of [`MIGRATIONS_CONNECTION`] (`database/roles.sql`).
const OWNER_USER: &str = "opencash_owner";

/// The cache pool's size unless `DB_CACHE_MAX_CONNECTIONS` sets one: a rate-limit count or a cache
/// read holds a connection for one short statement, so a few serve every request.
const CACHE_MAX_CONNECTIONS: u32 = 4;

#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);

    database
        .add_connection(
            "postgres",
            ConnectionConfig::new("postgres://opencash@127.0.0.1/opencash")
                .initialize(REFUSE_BYPASSING_RLS)
                .initialize(REFUSE_THE_OWNER),
        )
        .apply_env(env);
    // NOTE: laravel-rust 0.4 cache.md, "The database store": on the store's connection a cache write
    // joins the transaction, and a refused request rolls its transaction back, rate-limit counts too.
    let mut cache = database.connections[&database.default].clone();
    cache.max_connections = env.get("DB_CACHE_MAX_CONNECTIONS").unwrap_or(CACHE_MAX_CONNECTIONS);
    database.add_connection(CACHE_CONNECTION, cache);
    // `DB_REKEY_URL` names the rekey user's own credentials. Only a local or test server, which
    // trusts its users, lets the pool reach the default connection's database as that user.
    let environment = env.get::<Environment>("APP_ENV").unwrap_or_default();
    let trusted = matches!(environment, Environment::Local | Environment::Testing);
    let mut rekey = database.connections[&database.default].clone();
    rekey.source = match (env.get::<String>("DB_REKEY_URL"), &rekey.source) {
        (Some(url), _) => Source::Url(url),
        (None, Source::Url(url)) if trusted => Source::Url(as_user(url, REKEY_USER)),
        _ => panic!("the database connection `{REKEY_CONNECTION}` needs DB_REKEY_URL outside APP_ENV=local or testing"),
    };
    // Every query of the rekey pool goes to its own URL, never to a replica or writer of the app's.
    rekey.write = None;
    rekey.read = None;
    rekey.sticky = false;
    rekey.max_connections = 1;
    database.add_connection(REKEY_CONNECTION, rekey);
    // `DB_ADMIN_URL` names the admin user's own credentials, as `DB_REKEY_URL` does for its user.
    let mut admin = database.connections[&database.default].clone();
    admin.source = match (env.get::<String>("DB_ADMIN_URL"), &admin.source) {
        (Some(url), _) => Source::Url(url),
        (None, Source::Url(url)) if trusted => Source::Url(as_user(url, ADMIN_USER)),
        _ => panic!("the database connection `{ADMIN_CONNECTION}` needs DB_ADMIN_URL outside APP_ENV=local or testing"),
    };
    admin.write = None;
    admin.read = None;
    admin.sticky = false;
    admin.max_connections = 2;
    let admin = admin.initialize(REFUSE_ANOTHER_USER);
    database.add_connection(ADMIN_CONNECTION, admin);
    // `DB_MIGRATIONS_URL` names the owner's credentials, set only where migrations run, so a
    // server that lacks it holds no right to change the schema.
    let default = &database.connections[&database.default];
    let owner = match (env.get::<String>("DB_MIGRATIONS_URL"), &default.source) {
        (Some(url), _) => Some(url),
        (None, Source::Url(url)) if trusted => Some(as_user(url, OWNER_USER)),
        _ => None,
    };
    if let Some(url) = owner {
        let mut migrations = ConnectionConfig::new(url).initialize(REFUSE_BYPASSING_RLS);
        migrations.max_connections = default.max_connections;
        migrations.time_precision = default.time_precision;
        migrations.sticky = false;
        // `refresh_database` builds a test's database through the default connection, so in
        // testing that connects as the owner and `src/testing.rs` runs each test as the app's user.
        if environment == Environment::Testing {
            let default = database.default.clone();
            database.add_connection(default, migrations.clone());
        }
        database.add_connection(MIGRATIONS_CONNECTION, migrations);
    }

    // NOTE: laravel-rust-database 0.4.0 `src/db/driver/tls.rs` accepts any server certificate for
    // `prefer` and `require`, so only `verify-full` checks whom the connection talks to. A writer or
    // replica given as a host keeps the source's options; one given as a URL brings its own.
    let local = environment.is_local();
    for (name, connection) in &database.connections {
        let source = match &connection.source {
            Source::Url(url) => Some(url),
            _ => None,
        };
        let endpoints = [&connection.write, &connection.read].into_iter().flatten();
        let urls = endpoints
            .flat_map(|endpoint| &endpoint.hosts)
            .filter_map(|host| match host {
                Host::Url(url) => Some(url),
                Host::Address(_) => None,
            });
        for url in source.into_iter().chain(urls) {
            assert!(
                local || verifies_the_server(url),
                "the database connection `{name}` must use sslmode=verify-full outside APP_ENV=local"
            );
        }
    }

    database
}

/// Puts `user`, without a password, in place of the credentials of a PostgreSQL URL, and drops a
/// `user` or `password` from its query.
fn as_user(url: &str, user: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    let host = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    let (path, query) = tail.split_once('?').unwrap_or((tail, ""));
    let query: Vec<&str> = query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .filter(|pair| !matches!(pair.split_once('=').map_or(*pair, |(key, _)| key), "user" | "password"))
        .collect();
    if query.is_empty() {
        format!("{scheme}://{user}@{host}{path}")
    } else {
        format!("{scheme}://{user}@{host}{path}?{}", query.join("&"))
    }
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

#[cfg(test)]
mod tests;
