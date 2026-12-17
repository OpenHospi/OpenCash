// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Captures the log lines a test's own code writes.

use std::io::Write;
use std::sync::{Arc, LazyLock, Mutex};

use tracing::Dispatch;
use tracing::instrument::WithSubscriber;
use tracing::subscriber::NoSubscriber;

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("the log lock").extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Runs `run` under a subscriber that keeps every line it logs, without colour, and returns the
/// lines with the output of `run`.
pub(crate) async fn capture<T>(run: impl IntoFuture<Output = T>) -> (String, T) {
    // NOTE: tracing-core 0.1.37 callsite.rs, `Dispatchers::rebuilder`: while one dispatcher is
    // registered, a log line another test reaches first is switched off for every thread; with a
    // second one registered, each line asks every dispatcher, this test's included.
    static SECOND: LazyLock<Dispatch> = LazyLock::new(|| Dispatch::new(NoSubscriber::default()));
    LazyLock::force(&SECOND);
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let dispatch = Dispatch::new(subscriber);
    let _default = tracing::dispatcher::set_default(&dispatch);
    // The run carries the subscriber on whichever thread polls it, so other tests' lines stay out.
    let output = run.into_future().with_subscriber(dispatch.clone()).await;
    let lines = String::from_utf8(log.0.lock().expect("the log lock").clone()).expect("UTF-8");

    (lines, output)
}
