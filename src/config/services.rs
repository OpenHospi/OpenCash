// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::net::IpAddr;

use laravel::config::Section;
use laravel::config::app::Environment;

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
    /// The token of every admin request, whose policy opens a signup's sealed contact and nothing
    /// else, so no admin handler can reach a vereniging's key.
    #[env("OPENBAO_ADMIN_TOKEN", required)]
    pub admin_token: String,
    /// The token that deletes a vereniging's Transit key, set only for `vereniging:delete-departed`,
    /// which its own system user runs; the app's token cannot delete a key.
    #[env("OPENBAO_DELETION_TOKEN")]
    pub deletion_token: Option<String>,
}

impl OpenBao {
    /// Returns whether the app may reach OpenBao at `address`: over https, or over plain http
    /// only to a loopback address on a local or test server.
    // NOTE: ASVS 5.0 12.3.1 and 12.3.3: every connection, internal ones too, uses TLS and never
    // falls back to plain text; a loopback address never leaves the machine.
    #[must_use]
    pub fn reachable_safely(address: &str, environment: &Environment) -> bool {
        let Some((scheme, rest)) = address.split_once("://") else {
            return false;
        };
        if scheme.eq_ignore_ascii_case("https") {
            return true;
        }
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let host = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
        let host = match host.strip_prefix('[') {
            Some(bracketed) => bracketed.split_once(']').map_or(bracketed, |(ip, _)| ip),
            None => host.split_once(':').map_or(host, |(name, _)| name),
        };
        scheme.eq_ignore_ascii_case("http")
            && matches!(environment, Environment::Local | Environment::Testing)
            && host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
    }
}

/// The local socket of the clamd daemon that scans uploads (ARCHITECTURE 4.10).
#[derive(Clone, Section)]
pub struct ClamdSocket {
    /// The socket path; Ubuntu's `clamav-daemon` listens on this one.
    #[env("CLAMD_SOCKET", default = "/run/clamav/clamd.ctl")]
    pub path: String,
}

/// The VIES REST service of the European Commission that confirms a btw-id.
#[derive(Clone, Section)]
pub struct Vies {
    /// The base of the service, before `/check-vat-number`.
    #[env("VIES_URL", default = "https://ec.europa.eu/taxation_customs/vies/rest-api")]
    pub url: String,
}
