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

/// The connection of the database cache store, the default connection's database in a pool of
/// its own, so a count written there outlives the request's transaction.
pub(super) const CACHE_CONNECTION: &str = "cache";

/// The connection of the job that re-encrypts posted entries and linked documents under a new data
/// key, as the database user `opencash_rekey`, the only one their triggers let rewrite ciphertext.
pub const REKEY_CONNECTION: &str = "rekey";

/// The database user of [`REKEY_CONNECTION`] (`database/roles.sql`).
const REKEY_USER: &str = "opencash_rekey";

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
