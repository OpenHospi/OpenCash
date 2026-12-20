// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! OpenCash as the OAuth 2.1 authorization server of MCP clients (docs/ARCHITECTURE.md 4.15): its
//! issuer, the resource every code and token is bound to, the scopes and the lifetimes.

pub mod client;
pub mod server;
pub mod tools;

use std::fmt;

use laravel::time::SignedDuration;
use laravel::url;

/// The hidden context key under which a request to `/mcp` keeps its grant, which the audit record
/// and a posted entry name.
pub const GRANT: &str = "mcp_grant";

/// The largest request to `/mcp`, in megabytes of 1,048,576 bytes: a file a tool takes is up to
/// 10 MB, which base64 writes in under 14 MB (RFC 4648 section 4).
pub const MAX_BODY_MEGABYTES: usize = 14;

/// How long an authorization code may be redeemed.
// NOTE: ASVS 5.0 10.4.3: at most 1 minute at level 3, kept here although the server is level 2
// (owner, 2026-12-20, decision 7).
pub const CODE_LIFETIME: SignedDuration = SignedDuration::from_secs(60);

/// How long an access token is accepted.
// NOTE: draft-ietf-oauth-v2-1-13 7.1.3.5 ("Issue short-lived bearer tokens"); MCP 2026-07-28
// `security-considerations.mdx`, "Token Theft".
pub const ACCESS_LIFETIME: SignedDuration = SignedDuration::from_mins(10);

/// How long a refresh token stays valid without use.
// NOTE: owner, 2026-12-20 (#1135, decision 5).
pub const REFRESH_IDLE: SignedDuration = SignedDuration::from_hours(14 * 24);

/// How long a grant lasts at most from its first token, however often it is refreshed.
// NOTE: ASVS 5.0 10.4.8; owner, 2026-12-20 (#1135, decision 5).
pub const GRANT_LIFETIME: SignedDuration = SignedDuration::from_hours(90 * 24);

/// Returns the issuer identifier: the app's own URL without a trailing slash (RFC 8414 section 2).
#[must_use]
pub fn issuer() -> String {
    laravel::config().app.url.trim_end_matches('/').to_owned()
}

/// Returns the canonical URI of the MCP server, the only `resource` a code or token is issued for.
// NOTE: RFC 8707 section 2; MCP 2026-07-28 `basic/authorization/index.mdx`, "Canonical Server URI".
#[must_use]
pub fn resource() -> String {
    url::to("/mcp")
}

/// What a grant allows, never more than the user's role at the time of each call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Submit the own declaraties and read their status.
    Declaraties,
    /// Read what the role reads.
    BoekhoudingLezen,
    /// Change what the role may change.
    BoekhoudingSchrijven,
}

impl Scope {
    /// Every scope, in the order a set of them is written.
    pub const ALL: [Self; 3] = [Self::Declaraties, Self::BoekhoudingLezen, Self::BoekhoudingSchrijven];

    /// The scope's name on the wire.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Declaraties => "declaraties",
            Self::BoekhoudingLezen => "boekhouding:lezen",
            Self::BoekhoudingSchrijven => "boekhouding:schrijven",
        }
    }

    const fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// A set of scopes, written as names separated by one space (RFC 6749 section 3.3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scopes(u8);

impl Scopes {
    /// The scopes granted when a client asks for none: those MCP's protected resource metadata
    /// advertises, so writing needs a step-up (docs/research/mcp-server.md section 4.4).
    // NOTE: RFC 6749 section 3.3: without a `scope` the server uses a pre-defined default.
    pub const DEFAULT: Self = Self(Scope::Declaraties.bit() | Scope::BoekhoudingLezen.bit());

    /// Reads a `scope` parameter, refusing an unknown name and an empty list.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut scopes = Self::default();
        for name in text.split(' ') {
            let scope = Scope::ALL.into_iter().find(|scope| scope.name() == name)?;
            scopes.0 |= scope.bit();
        }
        Some(scopes)
    }

    /// Tells whether the set holds `scope`.
    #[must_use]
    pub const fn contains(self, scope: Scope) -> bool {
        self.0 & scope.bit() != 0
    }

    /// Returns the set without `scope`.
    #[must_use]
    pub const fn without(self, scope: Scope) -> Self {
        Self(self.0 & !scope.bit())
    }

    /// Tells whether every scope of `self` is in `other`.
    #[must_use]
    pub const fn within(self, other: Self) -> bool {
        self.0 & !other.0 == 0
    }

    /// Tells whether the set is empty.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The scopes of the set, in the order of [`Scope::ALL`].
    pub fn iter(self) -> impl Iterator<Item = Scope> {
        Scope::ALL.into_iter().filter(move |scope| self.contains(*scope))
    }
}

impl fmt::Display for Scopes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (at, scope) in self.iter().enumerate() {
            if at > 0 {
                formatter.write_str(" ")?;
            }
            formatter.write_str(scope.name())?;
        }
        Ok(())
    }
}
