// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::sync::LazyLock;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use laravel::config::database::{ConnectionConfig, Source};
use laravel::db::{self, AssertSqlSafe, DatabaseManager};
use laravel::testing::prelude::*;
use tokio::sync::OnceCell;

use super::verenigingen::{borrowed_database, two_verenigingen};

/// Runs the deferred constraints now, because a test's transaction never commits, and defers them
/// again for what the test does next.
///
/// The balance trigger of a journal entry, the standard kostenplaats of a vereniging and the
/// `accounts (vereniging_id, number_length)` foreign key are `INITIALLY DEFERRED` (PostgreSQL 18
/// documentation, SET CONSTRAINTS), so a test that asserts one of them calls this first.
// NOTE: PostgreSQL 18 documentation, SET CONSTRAINTS: the mode holds "within the current
// transaction", so a balance trigger left immediate would refuse the next posting's entry before
// its lines are in. Only the constraints that start deferred go back; `ALL DEFERRED` would also
// defer the penningmeester trigger, which starts immediate.
pub(crate) async fn check_now() -> laravel::Result<()> {
    db::query!("SET CONSTRAINTS ALL IMMEDIATE").statement().await?;
    db::query!(
        "DO $$
         DECLARE deferred text;
         BEGIN
             SELECT string_agg(DISTINCT format('%I.%I', n.nspname, c.conname), ', ') INTO deferred
               FROM pg_constraint c
               JOIN pg_namespace n ON n.oid = c.connamespace
              WHERE c.condeferred;
             IF deferred IS NOT NULL THEN
                 EXECUTE 'SET CONSTRAINTS ' || deferred || ' DEFERRED';
             END IF;
         END $$"
    )
    .statement()
    .await
    .map(drop)
}

/// A vereniging id no other test uses, so deleting its Transit key touches no other test.
///
/// Every numbered database copy counts its ids from the same start, so the keys of low ids are
/// shared by the tests that run at the same time; a test that deletes a key takes its ids from here
/// in a database of its own ([`with_own_database`]). Each call takes the next block of 1,000 ids, so
/// the verenigingen a test makes after setting its sequence to the id stay its own.
// NOTE: the clock only places the first block, so a throwaway OpenBao that outlives a run holds no
// key of the next run's ids. Two tests reading a clock with a resolution of a microsecond (macOS)
// in the same microsecond got the same id, and the first to delete the key broke the other.
pub(crate) fn unique_id() -> i64 {
    static NEXT: LazyLock<AtomicI64> = LazyLock::new(|| {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("the clock is past 1970")
            .as_nanos();
        AtomicI64::new(i64::try_from(nanos % 1_000_000_000_000).expect("fits") + 1_000_000_000_000)
    });
    NEXT.fetch_add(1_000, Ordering::Relaxed)
}

/// Runs `test` with an application on a pool of `connections` that commit, in a database of the
/// test's own that starts as a copy of the run's migrated template and [`two_verenigingen`] seeds.
///
/// The framework keeps each test's database copy between runs (laravel-rust `testing.md`, "The
/// copies stay between test runs"), so rows committed there would pile up; this database is
/// dropped and copied again, so it starts from the same state on every run.
// NOTE: about a hundred tests use this. Each ran `migrate:fresh` on its own database, and the
// tests that sort first ran those at once, next to the numbered copies the framework builds at the
// start of a run; the load pushed other tests' connection set-up past the framework's 5 s test
// acquire cap. The run now migrates one template and each test copies it (PostgreSQL 18
// documentation, CREATE DATABASE: `TEMPLATE`, `STRATEGY FILE_COPY`).
pub(crate) async fn with_own_database(
    app: &Application,
    test_name: &str,
    connections: u32,
    envs: &[(&str, &str)],
    test: impl AsyncFnOnce(&Application) -> laravel::Result<()>,
) -> laravel::Result<()> {
    static TEMPLATE: OnceCell<()> = OnceCell::const_new();

    let Source::Url(url) = &app.config().database.connections["postgres"].source else {
        panic!("DATABASE_URL is a URL");
    };
    // A test's default connection is the owner's (`src/config/database.rs`); the app's own URL
    // names the app's user, so the pools the test app derives from it connect as that user.
    let url = url.replacen("opencash_owner@", "opencash@", 1);
    let (address, options) = url
        .split_once('?')
        .map_or((url.as_str(), ""), |(address, query)| (address, query));
    let (server, base) = address.rsplit_once('/').expect("a URL names its database");
    let on = |database: &str| format!("{server}/{database}?{options}");
    let template = format!("{base}_committed_template");
    let name = format!("{base}_committed_{test_name}");
    let own_app = |database: &str, connections: u32| {
        app::configure().for_testing(env!("CARGO_MANIFEST_DIR")).with_envs([
            ("DATABASE_URL", on(database)),
            ("DB_MAX_CONNECTIONS", connections.to_string()),
            ("CLAMD_SOCKET", app::testing::fake_clamd().to_owned()),
            // The throwaway OpenBao's root token deletes keys, as the deletion token does on the server.
            (
                "OPENBAO_DELETION_TOKEN",
                std::env::var("OPENBAO_TOKEN").unwrap_or_default(),
            ),
        ])
    };
    let maintenance = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("DATABASE_URL", on("postgres"))])
        .create();
    let on_server = async |sql: String| {
        maintenance
            .scope(async || {
                db::default_connection()?
                    .query(AssertSqlSafe(sql))
                    .statement()
                    .await
                    .map(drop)
            })
            .await
    };

    TEMPLATE
        .get_or_try_init(async || {
            on_server(format!("DROP DATABASE IF EXISTS \"{template}\"")).await?;
            on_server(format!("CREATE DATABASE \"{template}\"")).await?;
            let migrated = own_app(&template, 1).create();
            migrated.command("migrate:fresh").await.assert_successful();
            // A database with a session open cannot be copied.
            migrated
                .scope(async || {
                    for connection in migrated.config().database.connections.keys() {
                        db::connection(connection)?.close().await;
                    }
                    Ok::<_, laravel::Error>(())
                })
                .await
        })
        .await?;
    on_server(format!("DROP DATABASE IF EXISTS \"{name}\"")).await?;
    on_server(format!(
        "CREATE DATABASE \"{name}\" TEMPLATE \"{template}\" STRATEGY FILE_COPY"
    ))
    .await?;

    let own = own_app(&name, connections)
        .with_envs(envs.iter().map(|&(key, value)| (key, value.to_owned())))
        .create();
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

#[laravel::test]
async fn the_app_user_owns_nothing_and_holds_no_ddl_right(_app: Application) -> laravel::Result<()> {
    let user = db::query!("SELECT current_user::text").scalar::<String>().await?;
    assert_eq!(user.as_deref(), Some("opencash"), "every test runs as the app's user");

    let owned = db::query!(
        "SELECT c.relname::text FROM pg_class c
         WHERE c.relnamespace = 'public'::regnamespace AND c.relowner = 'opencash'::regrole
         UNION ALL
         SELECT p.proname::text FROM pg_proc p
         WHERE p.pronamespace = 'public'::regnamespace AND p.proowner = 'opencash'::regrole
         UNION ALL
         SELECT n.nspname::text FROM pg_namespace n WHERE n.nspowner = 'opencash'::regrole
         UNION ALL
         SELECT d.datname::text FROM pg_database d WHERE d.datdba = 'opencash'::regrole"
    )
    .select_as::<String>()
    .await?;
    assert_eq!(owned, Vec::<String>::new());

    let rights = db::query!(
        "SELECT pg_has_role('opencash', 'opencash_owner', 'MEMBER'),
                has_schema_privilege('opencash', 'public', 'CREATE'),
                has_database_privilege('opencash', current_database(), 'CREATE'),
                has_database_privilege('opencash', current_database(), 'TEMPORARY'),
                has_table_privilege('opencash', 'migrations', 'SELECT, INSERT, UPDATE, DELETE')"
    )
    .select_one_as::<(bool, bool, bool, bool, bool)>()
    .await?;
    assert_eq!(rights, Some((false, false, false, false, false)));

    let wider = db::query!(
        "SELECT c.relname::text FROM pg_class c
         WHERE c.relnamespace = 'public'::regnamespace
           AND (c.relkind IN ('r', 'p', 'v', 'm', 'f')
                    AND has_table_privilege('opencash', c.oid, 'TRUNCATE, REFERENCES, TRIGGER, MAINTAIN')
                OR c.relkind = 'S' AND has_sequence_privilege('opencash', c.oid, 'UPDATE'))"
    )
    .select_as::<String>()
    .await?;
    assert_eq!(wider, Vec::<String>::new(), "the app's user reads and writes rows only");

    // A plpgsql body resolves its tables when it runs, so its search path is pinned; a SQL body
    // resolves them once, when the migration creates it.
    let unpinned = db::query!(
        "SELECT p.proname::text FROM pg_proc p JOIN pg_language l ON l.oid = p.prolang
         WHERE p.pronamespace = 'public'::regnamespace
           AND (l.lanname = 'plpgsql'
                    AND NOT coalesce('search_path=public, pg_temp' = ANY (p.proconfig), false)
                OR l.lanname = 'sql' AND p.prosqlbody IS NULL
                OR l.lanname NOT IN ('plpgsql', 'sql'))"
    )
    .select_as::<String>()
    .await?;
    assert_eq!(unpinned, Vec::<String>::new());

    Ok(())
}

/// Connects as the app's user itself, as production does, so a `SET ROLE` is judged by its rights.
#[laravel::test]
async fn the_app_user_cannot_undo_a_trigger_or_a_policy(app: Application) -> laravel::Result<()> {
    let (_, database) = borrowed_database(&app).await?;
    let opencash = app
        .resolve::<DatabaseManager>()
        .await
        .connect(ConnectionConfig::new(format!("postgres://opencash@{database}")))?;

    for (statement, refusal) in [
        ("ALTER TABLE journal_entries DISABLE TRIGGER USER", "must be owner"),
        ("ALTER TABLE audit_records DISABLE TRIGGER append_only", "must be owner"),
        (
            "ALTER TABLE journal_entries NO FORCE ROW LEVEL SECURITY",
            "must be owner",
        ),
        ("DROP POLICY vereniging ON journal_entries", "must be owner"),
        ("DROP TRIGGER posted ON journal_entries", "must be owner"),
        (
            "CREATE OR REPLACE FUNCTION current_vereniging() RETURNS bigint LANGUAGE sql RETURN 1",
            "permission denied for schema public",
        ),
        (
            "CREATE FUNCTION f() RETURNS int LANGUAGE sql RETURN 1",
            "permission denied for schema public",
        ),
        (
            "CREATE TABLE journal_entries_copy (id bigint)",
            "permission denied for schema public",
        ),
        (
            "CREATE TEMP TABLE audit_records (id bigint)",
            "permission denied to create temporary tables",
        ),
        ("SET ROLE opencash_owner", "permission denied to set role"),
        ("ALTER TABLE journal_entries OWNER TO opencash", "must be owner"),
    ] {
        let refused = opencash
            .query(AssertSqlSafe(statement))
            .statement()
            .await
            .expect_err(statement);
        assert!(refused.to_string().contains(refusal), "{statement}: {refused}");
    }

    Ok(())
}

/// The URL of the connection `name`, or `None` when the application has no such connection.
fn url_of(app: &Application, name: &str) -> Option<String> {
    match &app.config().database.connections.get(name)?.source {
        Source::Url(url) => Some(url.clone()),
        _ => None,
    }
}

#[laravel::test]
async fn only_where_migrations_run_does_a_connection_hold_the_owner(app: Application) {
    let owner = Some("postgres://opencash_owner@localhost/opencash?sslmode=verify-full".to_owned());
    let local = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "local"),
            (
                "DATABASE_URL",
                "postgres://opencash@localhost/opencash?sslmode=verify-full",
            ),
        ])
        .create();
    assert_eq!(url_of(&local, "migrations"), owner);
    assert_eq!(
        url_of(&local, "postgres").as_deref(),
        Some("postgres://opencash@localhost/opencash?sslmode=verify-full"),
        "the app itself connects as its own user"
    );
    assert_eq!(
        url_of(&app, "postgres"),
        url_of(&app, "migrations"),
        "a test database is built by its owner"
    );

    let url = "postgres://opencash@db.example.test/opencash?sslmode=verify-full";
    let production = [
        ("APP_ENV", "production"),
        ("DATABASE_URL", url),
        ("DB_REKEY_URL", url),
        ("DB_ADMIN_URL", url),
        ("ADMIN_HOST", "admin.example.test"),
        ("SITE_URL", "https://example.test"),
        ("ADMIN_NOTIFY_ADDRESS", "team@example.test"),
        ("OPENBAO_ADDR", "https://openbao.example.test:8200"),
        ("OPENBAO_TOKEN", "t"),
    ];
    let server = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs(production)
        .create();
    assert_eq!(
        url_of(&server, "migrations"),
        None,
        "a server holds no owner credentials"
    );

    let owner = "postgres://opencash_owner@db.example.test/opencash?sslmode=verify-full";
    let deploy = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs(production)
        .with_envs([("DB_MIGRATIONS_URL", owner)])
        .create();
    assert_eq!(url_of(&deploy, "migrations").as_deref(), Some(owner));
}

#[laravel::test]
async fn the_app_refuses_to_connect_as_the_owner(app: Application) -> laravel::Result<()> {
    let (_, database) = borrowed_database(&app).await?;
    let owner = format!("postgres://opencash_owner@{database}");
    let server = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("DATABASE_URL", owner.as_str()),
            ("DB_REKEY_URL", owner.as_str()),
            ("DB_ADMIN_URL", owner.as_str()),
            ("ADMIN_HOST", "admin.example.test"),
            ("SITE_URL", "https://example.test"),
            ("ADMIN_NOTIFY_ADDRESS", "team@example.test"),
            ("OPENBAO_ADDR", "https://openbao.example.test:8200"),
            ("OPENBAO_TOKEN", "t"),
        ])
        .create();

    let refused = server
        .scope(async || db::query!("SELECT 1").scalar::<i32>().await)
        .await
        .unwrap_err();
    assert!(format!("{refused:?}").contains("may change the schema"), "{refused:?}");

    Ok(())
}

/// `opencash-deploy` refuses a release whose `migrate:status` marks a migration `ran, not
/// registered` (deploy/hetzner/README.md, "Deploying and going back"); this pins the line it reads.
#[laravel::test]
async fn migrate_status_marks_a_migration_of_a_newer_release(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "migrate_status_newer_release", 1, &[], async |own| {
        let migrations = db::connection("migrations")?;
        db::query!(
            migrations,
            "INSERT INTO migrations (migration, batch) VALUES ('9999_12_31_000000_from_a_newer_release', 99)"
        )
        .statement()
        .await?;

        let status = own.command("migrate:status --database migrations").await;
        status.assert_successful();
        // The same filter as the deploy script's awk: the name, then the status at the line's end.
        let unknown: Vec<&str> = status
            .output()
            .lines()
            .filter(|line| line.ends_with(" ran, not registered"))
            .filter_map(|line| line.split_whitespace().next())
            .collect();
        assert_eq!(
            unknown,
            ["9999_12_31_000000_from_a_newer_release"],
            "{}",
            status.output()
        );

        Ok(())
    })
    .await
}

#[test]
fn two_calls_at_once_never_share_an_id() {
    let ids: Vec<i64> = std::thread::scope(|scope| {
        let calls: Vec<_> = (0..8).map(|_| scope.spawn(unique_id)).collect();
        calls.into_iter().map(|call| call.join().expect("a call")).collect()
    });
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), ids.len(), "{ids:?}");
    assert!(sorted.windows(2).all(|pair| pair[1] - pair[0] >= 1_000), "{ids:?}");
}
