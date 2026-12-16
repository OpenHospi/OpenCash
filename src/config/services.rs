// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only AND MIT

use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

/// The OpenBao server whose Transit engine wraps the data key of each vereniging.
#[derive(Clone, Section)]
pub struct OpenBao {
    /// The address of the server, such as `https://openbao.example.test:8200`.
    #[env("OPENBAO_ADDR", required)]
    pub address: String,
    /// The token of the app, whose policy allows creating Transit keys, wrapping and unwrapping.
    #[env("OPENBAO_TOKEN", required)]
    pub token: String,
}
