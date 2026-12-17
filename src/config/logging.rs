// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::logging::Logging;
use laravel::config::{self, Env};

/// The logging of `LOG_LEVEL`, without webauthn-rs-core's own lines.
// NOTE: webauthn-rs-core 0.6.3 `core.rs` logs a counter of 0 at error level, which every synced
// passkey sends (WebAuthn Level 3, 6.1.1); a refused ceremony is logged by OpenCash itself.
#[config::section]
fn logging(env: &Env) -> Logging {
    let mut logging = Logging::from_env(env);
    logging.level = format!("{},webauthn_rs_core=off", logging.level.as_str())
        .parse()
        .expect("LOG_LEVEL is a valid filter");

    logging
}
