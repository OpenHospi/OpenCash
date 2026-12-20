// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use app::mail::{SmtpRelay, SmtpTransport};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::mail::{self, Email, Message, Transport};
use laravel::testing::prelude::*;
use lettre::transport::smtp::client::{Certificate, CertificateStore, TlsParameters};
use rcgen::CertifiedKey;
use rustls::crypto::CryptoProvider;
use rustls::crypto::aws_lc_rs::{default_provider, kx_group};
use rustls::pki_types::PrivatePkcs8KeyDer;
use rustls::{NamedGroup, ServerConfig};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

/// What the fake relay saw of one session.
#[derive(Default)]
struct Received {
    peer: Option<SocketAddr>,
    commands: Vec<String>,
    group: Option<NamedGroup>,
    message: String,
}

/// Answers SMTP commands until QUIT, STARTTLS (returns true) or the end of the stream.
async fn session<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut BufReader<S>,
    extensions: &str,
    received: &mut Received,
) -> bool {
    loop {
        let mut line = String::new();
        if stream.read_line(&mut line).await.unwrap() == 0 {
            return false;
        }
        let command = line.split_whitespace().next().unwrap_or_default().to_ascii_uppercase();
        received.commands.push(command.clone());
        let reply = match command.as_str() {
            "EHLO" => format!("250-relay.example.test\r\n{extensions}"),
            "STARTTLS" => {
                stream.write_all(b"220 2.0.0 Ready to start TLS\r\n").await.unwrap();
                return true;
            }
            "DATA" => {
                stream.write_all(b"354 Go ahead\r\n").await.unwrap();
                loop {
                    let mut data = String::new();
                    stream.read_line(&mut data).await.unwrap();
                    if data == ".\r\n" {
                        break;
                    }
                    received.message.push_str(&data);
                }
                "250 2.0.0 OK\r\n".to_owned()
            }
            "QUIT" => {
                stream.write_all(b"221 2.0.0 Bye\r\n").await.unwrap();
                return false;
            }
            _ => "250 2.1.0 OK\r\n".to_owned(),
        };
        stream.write_all(reply.as_bytes()).await.unwrap();
    }
}

/// Runs one session of a fake relay that offers STARTTLS or not, and TLS with X25519MLKEM768 only.
async fn relay(listener: TcpListener, key: Arc<CertifiedKey<rcgen::KeyPair>>, starttls: bool) -> Received {
    let (stream, peer) = listener.accept().await.unwrap();
    let mut received = Received {
        peer: Some(peer),
        ..Received::default()
    };
    let mut plain = BufReader::new(stream);
    plain.write_all(b"220 relay.example.test ESMTP\r\n").await.unwrap();
    let extensions = if starttls {
        "250-8BITMIME\r\n250 STARTTLS\r\n"
    } else {
        "250 8BITMIME\r\n"
    };
    if session(&mut plain, extensions, &mut received).await {
        let provider = CryptoProvider {
            kx_groups: vec![kx_group::X25519MLKEM768],
            ..default_provider()
        };
        let config = ServerConfig::builder_with_provider(Arc::new(provider))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![key.cert.der().clone()],
                PrivatePkcs8KeyDer::from(key.signing_key.serialize_der()).into(),
            )
            .unwrap();
        let tls = TlsAcceptor::from(Arc::new(config))
            .accept(plain.into_inner())
            .await
            .unwrap();
        received.group = tls
            .get_ref()
            .1
            .negotiated_key_exchange_group()
            .map(|group| group.name());
        session(&mut BufReader::new(tls), "250 8BITMIME\r\n", &mut received).await;
    }
    received
}

/// A transport for `host`, trusting only the fake relay's certificate.
fn transport(host: &str, port: u16, key: &CertifiedKey<rcgen::KeyPair>) -> SmtpTransport {
    let relay = SmtpRelay {
        host: host.to_owned(),
        port,
        reply_to: "support@example.test".to_owned(),
        ca_file: None,
    };
    let tls = TlsParameters::builder("localhost".to_owned())
        .certificate_store(CertificateStore::None)
        .add_root_certificate(Certificate::from_der(key.cert.der().to_vec()).unwrap())
        .build_rustls()
        .unwrap();
    SmtpTransport::new(&relay, tls).unwrap()
}

fn key() -> Arc<CertifiedKey<rcgen::KeyPair>> {
    Arc::new(rcgen::generate_simple_self_signed(["localhost".to_owned()]).unwrap())
}

fn email(message: Message) -> Email {
    mail::render(
        message
            .from(("meldingen@example.test", "OpenCash"))
            .to("lid@example.test")
            .subject("Test")
            .text("Hallo"),
    )
    .unwrap()
}

/// The lines of the message's header, before the first empty line.
fn headers(message: &str) -> Vec<&str> {
    message.lines().take_while(|line| !line.is_empty()).collect()
}

#[laravel::test]
async fn sends_over_starttls_with_the_sender_and_the_reply_to_address(_app: Application) {
    let key = key();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let fake = tokio::spawn(relay(listener, key.clone(), true));

    transport("localhost", port, &key)
        .send(&email(Message::new()))
        .await
        .unwrap();

    let received = fake.await.unwrap();
    assert_eq!(
        received.commands,
        ["EHLO", "STARTTLS", "EHLO", "MAIL", "RCPT", "DATA", "QUIT"]
    );
    // NOTE: RFC 10024 §7.1: the relay offers only X25519MLKEM768, so the process-wide aws-lc-rs
    // provider is what lettre's handshake ran on.
    assert_eq!(received.group, Some(NamedGroup::X25519MLKEM768));
    let headers = headers(&received.message);
    assert!(
        headers.contains(&"From: \"OpenCash\" <meldingen@example.test>"),
        "{headers:?}"
    );
    assert!(headers.contains(&"Reply-To: support@example.test"), "{headers:?}");
}

#[laravel::test]
async fn keeps_the_reply_to_address_a_message_names(_app: Application) {
    let key = key();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let fake = tokio::spawn(relay(listener, key.clone(), true));

    let message = Message::new().reply_to("penningmeester@example.test");
    transport("localhost", port, &key).send(&email(message)).await.unwrap();

    let received = fake.await.unwrap();
    let reply_to: Vec<_> = headers(&received.message)
        .into_iter()
        .filter(|line| line.starts_with("Reply-To:"))
        .collect();
    assert_eq!(reply_to, ["Reply-To: <penningmeester@example.test>"]);
}

// NOTE: RFC 3207 §4: a client that requires TLS ends the session when the server offers no STARTTLS.
#[laravel::test]
async fn refuses_a_relay_without_starttls(_app: Application) {
    let key = key();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let fake = tokio::spawn(relay(listener, key.clone(), false));

    let error = transport("localhost", port, &key)
        .send(&email(Message::new()))
        .await
        .unwrap_err();

    assert!(error.to_string().contains("STARTTLS"), "{error}");
    let received = fake.await.unwrap();
    assert_eq!(received.commands, ["EHLO"]);
    assert!(received.message.is_empty());
}

#[laravel::test]
async fn gives_up_on_a_relay_that_does_not_answer(_app: Application) {
    let key = key();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    // Accepts the connection and never greets.
    let silent = tokio::spawn(async move { listener.accept().await.unwrap() });
    let mut transport = transport("localhost", port, &key);
    transport.timeout = Duration::from_millis(300);

    let error = transport.send(&email(Message::new())).await.unwrap_err();

    assert!(error.to_string().contains("did not finish within 300ms"), "{error}");
    drop(silent.await.unwrap());
}

// NOTE: the relay's allowlist holds IPv4 addresses only (owner, #109).
#[laravel::test]
async fn connects_to_the_ipv4_address_of_the_relay_only(_app: Application) {
    let key = key();
    let v4 = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = v4.local_addr().unwrap().port();
    let v6 = TcpListener::bind(("::1", port)).await.unwrap();
    let fake = tokio::spawn(relay(v4, key.clone(), true));
    let unused = tokio::spawn(async move { v6.accept().await.map(|(_, peer)| peer) });

    transport("localhost", port, &key)
        .send(&email(Message::new()))
        .await
        .unwrap();

    assert!(fake.await.unwrap().peer.unwrap().is_ipv4());
    assert!(!unused.is_finished());
    unused.abort();
}

#[laravel::test]
async fn refuses_a_relay_with_only_an_ipv6_address(_app: Application) {
    let key = key();
    let v6 = TcpListener::bind("[::1]:0").await.unwrap();
    let port = v6.local_addr().unwrap().port();
    let unused = tokio::spawn(async move { v6.accept().await.map(|(_, peer)| peer) });

    let error = transport("::1", port, &key)
        .send(&email(Message::new()))
        .await
        .unwrap_err();

    assert!(
        error.to_string().contains("could not resolve to any supported address"),
        "{error}"
    );
    assert!(!unused.is_finished());
    unused.abort();
}

/// The fake relay's certificate as a PEM file of its own, as `MAIL_CA_FILE` names one.
fn ca_file(key: &CertifiedKey<rcgen::KeyPair>, name: &str) -> String {
    let path = std::env::temp_dir().join(format!("opencash-mail-ca-{name}-{}.pem", std::process::id()));
    let der = STANDARD.encode(key.cert.der());
    std::fs::write(
        &path,
        format!("-----BEGIN CERTIFICATE-----\n{der}\n-----END CERTIFICATE-----\n"),
    )
    .unwrap();
    path.to_string_lossy().into_owned()
}

fn local_relay(port: u16, ca_file: Option<String>) -> SmtpRelay {
    SmtpRelay {
        host: "localhost".to_owned(),
        port,
        reply_to: "support@example.test".to_owned(),
        ca_file,
    }
}

#[laravel::test]
async fn trusts_the_ca_of_mail_ca_file_for_a_local_relay(_app: Application) {
    let key = key();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let fake = tokio::spawn(relay(listener, key.clone(), true));
    let relay = local_relay(port, Some(ca_file(&key, "trusted")));

    SmtpTransport::new(&relay, relay.tls().unwrap())
        .unwrap()
        .send(&email(Message::new()))
        .await
        .unwrap();

    let received = fake.await.unwrap();
    assert_eq!(received.commands.last().map(String::as_str), Some("QUIT"));
    assert!(!received.message.is_empty());
}

#[laravel::test]
async fn checks_a_relay_against_the_public_roots_without_mail_ca_file(_app: Application) {
    let key = key();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let fake = tokio::spawn(relay(listener, key.clone(), true));
    let relay = local_relay(port, None);

    let error = SmtpTransport::new(&relay, relay.tls().unwrap())
        .unwrap()
        .send(&email(Message::new()))
        .await
        .unwrap_err();

    assert!(error.to_string().contains("UnknownIssuer"), "{error}");
    // The relay's side of the refused handshake fails, so no message reached it.
    assert!(fake.await.is_err());
}

/// A production database address the configuration accepts; the test never connects.
const DATABASE: &str = "postgres://opencash@db.example.test/opencash?sslmode=verify-full&sslrootcert=system";

#[test]
#[should_panic(expected = "MAIL_CA_FILE is for a local relay and is refused under APP_ENV=production")]
fn production_refuses_mail_ca_file() {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("DATABASE_URL", DATABASE),
            ("DB_REKEY_URL", DATABASE),
            ("DB_ADMIN_URL", DATABASE),
            ("ADMIN_HOST", "admin.example.test"),
            ("SITE_URL", "https://example.test"),
            ("ADMIN_NOTIFY_ADDRESS", "team@example.test"),
            ("OPENBAO_ADDR", "https://openbao.example.test:8200"),
            ("OPENBAO_TOKEN", "t"),
            ("MAIL_MAILER", "smtp"),
            ("MAIL_HOST", "smtp-relay.example.test"),
            ("MAIL_PORT", "587"),
            ("MAIL_REPLY_TO_ADDRESS", "support@example.test"),
            ("MAIL_CA_FILE", "/tmp/local-ca.pem"),
        ])
        .create();
}
