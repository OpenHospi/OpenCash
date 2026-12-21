// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::logging::Logging;
use laravel::config::{self, Env};

/// The logging of `LOG_LEVEL`, without webauthn-rs-core's own lines and with rmcp at `info` at most.
// NOTE: webauthn-rs-core 0.6.3 `core.rs` logs a counter of 0 at error level, which every synced
// passkey sends (WebAuthn Level 3, 6.1.1); a refused ceremony is logged by OpenCash itself. rmcp
// 3.16.0 `service.rs` logs each request's payload at trace level, tool arguments included (ASVS 5.0
// 16.2.5), so a directive of `LOG_LEVEL` for rmcp is dropped.
#[config::section]
fn logging(env: &Env) -> Logging {
    let mut logging = Logging::from_env(env);
    let mut directives: Vec<&str> = logging
        .level
        .as_str()
        .split(',')
        .filter(|directive| !directive.starts_with("rmcp"))
        .collect();
    directives.extend(["webauthn_rs_core=off", "rmcp=info"]);
    logging.level = directives.join(",").parse().expect("LOG_LEVEL is a valid filter");

    logging
}
