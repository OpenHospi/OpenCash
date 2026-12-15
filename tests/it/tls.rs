// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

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
