// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;

/// The reverse proxies whose `X-Forwarded-For` the application trusts for the client's address.
#[derive(Clone, Section)]
pub struct TrustedProxies {
    /// IP addresses or networks, comma-separated; empty trusts no proxy.
    #[env("TRUSTED_PROXIES", separator = ",")]
    pub addresses: Vec<String>,
}
