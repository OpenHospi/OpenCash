// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::sync::Arc;

use laravel::testing::prelude::*;
use rustls::crypto::aws_lc_rs::{default_provider, kx_group};
use rustls::crypto::{CryptoProvider, SupportedKxGroup};
use rustls::pki_types::{PrivatePkcs8KeyDer, ServerName};
use rustls::{ClientConfig, ClientConnection, NamedGroup, RootCertStore, ServerConfig, ServerConnection};

/// Runs a handshake from a client on the process-wide provider to a rustls server offering `groups`.
fn negotiated_group(groups: &[&'static dyn SupportedKxGroup]) -> NamedGroup {
    let key = rcgen::generate_simple_self_signed(["localhost".to_owned()]).unwrap();
    let mut roots = RootCertStore::empty();
    roots.add(key.cert.der().clone()).unwrap();
    let installed = CryptoProvider::get_default().expect("the application installs a provider");
    let client = ClientConfig::builder_with_provider(installed.clone())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();

    let provider = CryptoProvider {
        kx_groups: groups.to_vec(),
        ..default_provider()
    };
    let server = ServerConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![key.cert.der().clone()],
            PrivatePkcs8KeyDer::from(key.signing_key.serialize_der()).into(),
        )
        .unwrap();

    let name = ServerName::try_from("localhost").unwrap();
    let mut client = ClientConnection::new(Arc::new(client), name).unwrap();
    let mut server = ServerConnection::new(Arc::new(server)).unwrap();
    let mut wire = Vec::new();
    while client.is_handshaking() || server.is_handshaking() {
        client.write_tls(&mut wire).unwrap();
        let mut sent = wire.as_slice();
        while !sent.is_empty() {
            server.read_tls(&mut sent).unwrap();
            server.process_new_packets().unwrap();
        }
        wire.clear();
        server.write_tls(&mut wire).unwrap();
        let mut sent = wire.as_slice();
        while !sent.is_empty() {
            client.read_tls(&mut sent).unwrap();
            client.process_new_packets().unwrap();
        }
        wire.clear();
    }
    client.negotiated_key_exchange_group().unwrap().name()
}

// NOTE: RFC 10024 §7.1, X25519MLKEM768 is the hybrid group the client must win with.
#[laravel::test]
async fn outbound_tls_negotiates_x25519mlkem768(_app: Application) {
    let group = negotiated_group(&[kx_group::X25519MLKEM768, kx_group::X25519]);
    assert_eq!(group, NamedGroup::X25519MLKEM768);
}

#[laravel::test]
async fn outbound_tls_still_connects_to_a_classical_server(_app: Application) {
    let group = negotiated_group(&[kx_group::X25519]);
    assert_eq!(group, NamedGroup::X25519);
}

const OPENBAO: [(&str, &str); 2] = [
    ("OPENBAO_ADDR", "https://openbao.example.test:8200"),
    ("OPENBAO_TOKEN", "t"),
];

/// Starts the application in `environment` with `url` as DATABASE_URL, DB_REKEY_URL and DB_ADMIN_URL; it never
/// connects.
fn start(environment: &str, url: &str) {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", environment),
            ("DATABASE_URL", url),
            ("DB_REKEY_URL", url),
            ("DB_ADMIN_URL", url),
            ("ADMIN_HOST", "admin.example.test"),
            ("SITE_URL", "https://example.test"),
            ("ADMIN_NOTIFY_ADDRESS", "team@example.test"),
        ])
        .with_envs(OPENBAO)
        .create();
}

#[test]
#[should_panic(expected = "needs DB_REKEY_URL outside APP_ENV=local or testing")]
fn production_needs_the_rekey_users_own_url() {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("ADMIN_NOTIFY_ADDRESS", "team@example.test"),
            (
                "DATABASE_URL",
                "postgres://opencash@db.example.test/opencash?sslrootcert=system",
            ),
        ])
        .with_envs(OPENBAO)
        .create();
}

// NOTE: laravel-rust-database 0.4.0 `src/db/driver/tls.rs` accepts any certificate for `prefer`
// and `require`; outside APP_ENV=local only `verify-full` may start the server.
#[test]
#[should_panic(expected = "must use sslmode=verify-full outside APP_ENV=local")]
fn production_refuses_sslmode_require() {
    start(
        "production",
        "postgres://opencash@db.example.test/opencash?sslmode=require",
    );
}

#[test]
#[should_panic(expected = "must use sslmode=verify-full outside APP_ENV=local")]
fn production_refuses_a_url_without_sslmode() {
    start("production", "postgres://opencash@db.example.test/opencash");
}

#[test]
#[should_panic(expected = "must use sslmode=verify-full outside APP_ENV=local")]
fn staging_refuses_sslmode_verify_ca() {
    start(
        "staging",
        "postgres://opencash@db.example.test/opencash?sslmode=verify-ca&sslrootcert=ca.crt",
    );
}

#[test]
#[should_panic(expected = "must use sslmode=verify-full outside APP_ENV=local")]
fn testing_refuses_sslmode_prefer() {
    start("testing", "postgres://opencash@localhost/opencash?sslmode=prefer");
}

#[test]
#[should_panic(expected = "must use sslmode=verify-full outside APP_ENV=local")]
fn the_last_sslmode_decides_as_in_the_driver() {
    start(
        "production",
        "postgres://opencash@db.example.test/opencash?sslmode=verify-full&sslmode=require",
    );
}

/// Starts production with a verified source and `extra` set on top; it never connects.
fn start_with(extra: (&str, &str)) {
    let url = "postgres://opencash@db.example.test/opencash?sslmode=verify-full";
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("DATABASE_URL", url),
            ("DB_REKEY_URL", url),
            ("DB_ADMIN_URL", url),
            ("ADMIN_HOST", "admin.example.test"),
            ("SITE_URL", "https://example.test"),
            ("ADMIN_NOTIFY_ADDRESS", "team@example.test"),
            extra,
        ])
        .with_envs(OPENBAO)
        .create();
}

#[test]
#[should_panic(expected = "must use sslmode=verify-full outside APP_ENV=local")]
fn production_refuses_a_writer_without_verify_full() {
    start_with((
        "DB_WRITE_URL",
        "postgres://opencash@primary.example.test/opencash?sslmode=require",
    ));
}

#[test]
#[should_panic(expected = "must use sslmode=verify-full outside APP_ENV=local")]
fn production_refuses_a_replica_url_without_verify_full() {
    start_with((
        "DB_READ_HOSTS",
        "replica-1.example.test,postgres://reader@replica-2.example.test/opencash",
    ));
}

#[test]
fn production_starts_with_verified_writer_and_replicas() {
    start_with((
        "DB_READ_HOSTS",
        "replica-1.example.test:5432,postgres://reader@replica-2.example.test/opencash?sslmode=verify-full",
    ));
    start_with((
        "DB_WRITE_URL",
        "postgres://opencash@primary.example.test/opencash?sslrootcert=system",
    ));
}

#[test]
fn production_starts_with_sslmode_verify_full() {
    start(
        "production",
        "postgres://opencash@db.example.test/opencash?sslmode=verify-full&sslrootcert=ca.crt",
    );
}

#[test]
fn sslrootcert_system_alone_means_verify_full() {
    start(
        "production",
        "postgres://opencash@db.example.test/opencash?sslrootcert=system",
    );
}

#[test]
fn local_development_may_use_any_sslmode() {
    start("local", "postgres://opencash@localhost/opencash?sslmode=disable");
}
