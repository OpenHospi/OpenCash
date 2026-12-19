// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::foundation::ApplicationBuilder;
use laravel::{Application, db};

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

/// Configures the application for tests, against the throwaway services only.
///
/// # Panics
///
/// Panics unless `OPENBAO_THROWAWAY_ADDR` names the `OPENBAO_ADDR` of the run, as
/// `scripts/dev/with-scratch-services.sh` and CI's `.github/actions/openbao` set them.
pub fn configure() -> ApplicationBuilder {
    // Every vereniging a test creates gets a Transit key, which the test's rollback leaves in
    // OpenBao. Ids repeat across the test database copies, so a test cannot delete its key without
    // breaking a parallel one; the run uses an OpenBao that is thrown away after it instead.
    let openbao = std::env::var("OPENBAO_ADDR").ok();
    assert!(
        openbao.is_some() && openbao == std::env::var("OPENBAO_THROWAWAY_ADDR").ok(),
        "the tests leave a Transit key per vereniging in the OpenBao they use; run them under \
         scripts/dev/with-scratch-services.sh <dir> -- cargo test, which starts one to throw away"
    );
    // The throwaway OpenBao's root token also deletes keys, as the deletion token does on the server.
    let deletion_token = std::env::var("OPENBAO_TOKEN").unwrap_or_default();
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("OPENBAO_DELETION_TOKEN", deletion_token.as_str()),
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            // A test runs in one transaction, so four connections are plenty; at 6 test threads
            // (scripts/dev/with-scratch-services.sh) a run stays under max_connections = 100.
            ("DB_MAX_CONNECTIONS", "4"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
        // The database is built as its owner (`src/config/database.rs`); the test itself runs as
        // the app's user, for the rest of its transaction.
        .booted(|_| async { db::query!("SET LOCAL ROLE opencash").statement().await.map(drop) })
}
