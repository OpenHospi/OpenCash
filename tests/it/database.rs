// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::database::Source;
use laravel::db::{self, AssertSqlSafe};
use laravel::testing::prelude::*;

use super::verenigingen::two_verenigingen;

/// Runs the deferred constraints now, because a test's transaction never commits.
///
/// The balance trigger of a journal entry, the standard kostenplaats of a vereniging and the
/// `accounts (vereniging_id, number_length)` foreign key are `INITIALLY DEFERRED` (PostgreSQL 18
/// documentation, SET CONSTRAINTS), so a test that asserts one of them calls this first.
pub(crate) async fn check_now() -> laravel::Result<()> {
    db::query!("SET CONSTRAINTS ALL IMMEDIATE").statement().await.map(drop)
}

/// Runs `test` with an application on a pool of `connections` that commit, in a database of the test's own that
/// `migrate:fresh` rebuilds first and [`two_verenigingen`] seeds.
///
/// The framework keeps each test's database copy between runs (laravel-rust `testing.md`, "The
/// copies stay between test runs"), so rows committed there would pile up; this database starts
/// from the same state on every run.
pub(crate) async fn with_own_database(
    app: &Application,
    test_name: &str,
    connections: u32,
    envs: &[(&str, &str)],
    test: impl AsyncFnOnce(&Application) -> laravel::Result<()>,
) -> laravel::Result<()> {
    let Source::Url(url) = &app.config().database.connections["postgres"].source else {
        panic!("DATABASE_URL is a URL");
    };
    let (address, options) = url
        .split_once('?')
        .map_or((url.as_str(), ""), |(address, query)| (address, query));
    let (server, base) = address.rsplit_once('/').expect("a URL names its database");
    let on = |database: &str| format!("{server}/{database}?{options}");
    let name = format!("{base}_committed_{test_name}");

    let maintenance = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("DATABASE_URL", on("postgres"))])
        .create();
    maintenance
        .scope(async || {
            let exists = db::query!("SELECT EXISTS (SELECT FROM pg_database WHERE datname = {name})")
                .scalar::<bool>()
                .await?;
            if exists != Some(true) {
                let create = format!("CREATE DATABASE \"{name}\"");
                db::default_connection()?
                    .query(AssertSqlSafe(create))
                    .statement()
                    .await?;
            }

            Ok::<_, laravel::Error>(())
        })
        .await?;

    let own = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("DATABASE_URL", on(&name)),
            ("DB_MAX_CONNECTIONS", connections.to_string()),
        ])
        .with_envs(envs.iter().map(|&(key, value)| (key, value.to_owned())))
        .create();
    own.command("migrate:fresh").await.assert_successful();
    own.scope(async || {
        two_verenigingen().await?;
        test(&own).await
    })
    .await
}

#[laravel::test]
async fn the_cache_pool_has_its_own_smaller_limit(app: Application) {
    let connections = &app.config().database.connections;
    assert_eq!(connections["cache"].max_connections, 4);

    let set = app::testing::configure()
        .with_envs([("DB_CACHE_MAX_CONNECTIONS", "2"), ("DB_MAX_CONNECTIONS", "8")])
        .create();
    let connections = &set.config().database.connections;
    assert_eq!(connections["cache"].max_connections, 2);
    assert_eq!(connections["postgres"].max_connections, 8);
}
