// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::OnceLock;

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
            ("CLAMD_SOCKET", fake_clamd()),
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

/// The EICAR anti-malware test file, which every scanner reports and which does no harm. It is
/// joined at run time, so no source file or binary carries it whole for a scanner to flag.
#[must_use]
pub fn eicar() -> Vec<u8> {
    [
        "X5O!P%@AP[4\\PZX54(P^)7CC)7}$",
        "EICAR-STANDARD-",
        "ANTIVIRUS-TEST-FILE!$H+H*",
    ]
    .concat()
    .into_bytes()
}

/// The socket of a clamd stand-in for the run: it answers INSTREAM as clamd does, and reports a
/// stream that holds [`eicar`] and passes every other.
///
/// # Panics
///
/// Panics when the socket cannot be bound in the temporary directory.
#[must_use]
pub fn fake_clamd() -> &'static str {
    static SOCKET: OnceLock<String> = OnceLock::new();
    SOCKET.get_or_init(|| {
        // A socket path is at most about 100 bytes, which a temporary directory may already pass.
        let path = std::path::Path::new("/tmp").join(format!("opencash-clamd-{}.sock", std::process::id()));
        // A socket left by an earlier run of the same process id is in the way.
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).expect("the fake clamd binds its socket");
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                std::thread::spawn(move || answer(stream));
            }
        });
        path.to_string_lossy().into_owned()
    })
}

fn answer(mut stream: UnixStream) -> std::io::Result<()> {
    let mut command = [0; 10];
    stream.read_exact(&mut command)?;
    if &command != b"zINSTREAM\0" {
        return stream.write_all(b"UNKNOWN COMMAND\0");
    }
    let mut data = Vec::new();
    loop {
        let mut length = [0; 4];
        stream.read_exact(&mut length)?;
        let length = u32::from_be_bytes(length) as usize;
        if length == 0 {
            break;
        }
        let start = data.len();
        data.resize(start + length, 0);
        stream.read_exact(&mut data[start..])?;
    }
    let eicar = eicar();
    let reply: &[u8] = if data.windows(eicar.len()).any(|window| window == eicar) {
        b"stream: Eicar-Signature FOUND\0"
    } else {
        b"stream: OK\0"
    };
    stream.write_all(reply)
}
