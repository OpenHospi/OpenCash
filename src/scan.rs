// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The malware scan of every upload whose bytes OpenCash keeps and serves again
//! (docs/ARCHITECTURE.md 4.10).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use laravel::errors::Status;
use laravel::task;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;

/// The longest a scan may take, the connection included: a 32 MB audit file takes a second or two.
// NOTE: OWASP ASVS 5.0 15.2.2: the wait on clamd is bounded; no specification sets the number, our
// own design.
pub const MAX_SCAN_TIME: Duration = Duration::from_secs(30);

/// The bytes sent to clamd in one chunk.
const CHUNK: usize = 64 * 1024;

/// The most bytes of clamd's reply OpenCash reads; a verdict is one short line.
const MAX_REPLY: u64 = 1024;

/// Why a scan refused an upload.
#[derive(Clone, Debug, thiserror::Error, Status)]
pub enum ScanError {
    #[error("the file carries known malware ({0})")]
    #[status(422)]
    Infected(String),
    #[error("the malware scan is unavailable: {0}")]
    #[status(503)]
    Unavailable(Arc<str>),
}

impl ScanError {
    /// The key of the message the upload's field shows.
    #[must_use]
    pub const fn message(&self) -> &'static str {
        match self {
            Self::Infected(_) => "fileInfected",
            Self::Unavailable(_) => "scanUnavailable",
        }
    }
}

/// The clamd daemon on the app server, reached over its local socket. The application holds one,
/// as a service.
pub struct Clamd {
    socket: PathBuf,
    timeout: Duration,
}

impl Clamd {
    /// clamd at `socket`, with `timeout` for a whole scan; the application uses `CLAMD_SOCKET` and
    /// [`MAX_SCAN_TIME`].
    #[must_use]
    pub fn new(socket: impl Into<PathBuf>, timeout: Duration) -> Self {
        Self {
            socket: socket.into(),
            timeout,
        }
    }

    // NOTE: ClamAV 1.5 "clamd Protocol" (docs/specs/clamav-docs/clamav-documentation/src/manual/
    // Usage/ClamdProtocol.md), INSTREAM and "Reading Replies": the `z` command, chunks of a 4-byte
    // big-endian length and the data, a zero-length chunk to end, one NUL-terminated reply. The
    // bytes go over the socket only, so the plaintext of an upload never touches the disk.
    async fn instream(&self, bytes: &[u8]) -> std::io::Result<String> {
        let mut stream = UnixStream::connect(&self.socket).await?;
        stream.write_all(b"zINSTREAM\0").await?;
        for chunk in bytes.chunks(CHUNK) {
            let length = u32::try_from(chunk.len()).map_err(std::io::Error::other)?;
            stream.write_all(&length.to_be_bytes()).await?;
            stream.write_all(chunk).await?;
        }
        stream.write_all(&0_u32.to_be_bytes()).await?;
        let mut reply = Vec::new();
        stream.take(MAX_REPLY).read_to_end(&mut reply).await?;
        let reply = reply.strip_suffix(b"\0").unwrap_or(&reply);

        Ok(String::from_utf8_lossy(reply).into_owned())
    }
}

/// Scans an upload before anything of it is kept. A file clamd reports is refused, and so is
/// every upload while clamd cannot answer within [`MAX_SCAN_TIME`]: the scan fails closed.
///
/// # Errors
///
/// Returns [`ScanError::Infected`] for known malware, and [`ScanError::Unavailable`] when clamd
/// is unreachable, slow or answers anything but a verdict.
// NOTE: OWASP ASVS 5.0 5.4.3: files from untrusted sources are scanned by an antivirus scanner so
// OpenCash never serves known malicious content. The log carries the verdict, never the file, its
// name or its hash.
pub async fn check(bytes: &[u8]) -> Result<(), ScanError> {
    let clamd = laravel::resolve::<Clamd>()
        .await
        .map_err(|error| unavailable(&error.to_string()))?;
    let reply = match task::timeout(clamd.timeout, clamd.instream(bytes)).await {
        Ok(Ok(reply)) => reply,
        Ok(Err(error)) => return Err(unavailable(&error.to_string())),
        Err(_) => return Err(unavailable("no verdict within the time limit")),
    };
    match reply.strip_prefix("stream: ") {
        Some("OK") => Ok(()),
        Some(found) if found.ends_with(" FOUND") => {
            let signature = found.trim_end_matches(" FOUND").to_owned();
            tracing::warn!(signature = %signature, "an upload with known malware is refused");
            Err(ScanError::Infected(signature))
        }
        _ => Err(unavailable(&reply)),
    }
}

fn unavailable(reason: &str) -> ScanError {
    tracing::error!(reason = %reason, "the malware scan is unavailable, so the upload is refused");
    ScanError::Unavailable(reason.into())
}
