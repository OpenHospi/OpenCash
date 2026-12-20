// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Finds an MCP client by its Client ID Metadata Document, the only registration OpenCash offers
//! (MCP 2026-07-28 `basic/authorization/client-registration.mdx`).

use std::net::{Ipv4Addr, Ipv6Addr};
use std::sync::LazyLock;
use std::time::Duration;

use aws_lc_rs::digest::{SHA256, digest};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::cache;
use laravel::errors::Status;
use laravel::http::client::Client;
use laravel::prelude::*;
use laravel::time::SignedDuration;
use serde::{Deserialize, Serialize};
use url::{Host, Url};

use crate::outbound;

/// The most of a document OpenCash reads.
// NOTE: draft-ietf-oauth-client-id-metadata-document-03 10.11 recommends 5 kilobytes.
const MAX_BYTES: usize = 5 * 1024;
/// The longest a document may take to arrive whole.
const ANSWER_TIME: Duration = Duration::from_secs(5);
/// How long a document is kept at most, whatever its cache headers say.
const MAX_AGE: i64 = 24 * 60 * 60;
/// How long a document without a `max-age` is kept.
// NOTE: CIMD-03 6.2: a minimum effective cache duration when the answer names none.
const MIN_AGE: i64 = 5 * 60;
/// The longest client name the consent page shows.
const MAX_NAME: usize = 100;

/// The client of every fetch of a metadata document: public addresses only, no redirect, https.
// NOTE: CIMD-03 6 (no redirects) and 10.7 (no special-use address, RFC 6890); ASVS 5.0 1.3.6.
static CLIENT: LazyLock<Client> = LazyLock::new(|| {
    outbound::public_client()
        .timeout(5.seconds())
        .connect_timeout(3.seconds())
        .configure_transport(|transport| transport.https_only(true))
});

/// Why a client was not found.
#[derive(Debug, thiserror::Error, Status)]
pub enum ClientError {
    /// The `client_id` is not a Client Identifier URL (CIMD-03 section 3).
    #[error("the client_id is not a Client Identifier URL")]
    #[status(400)]
    NotAnIdentifier,
    /// The document could not be read: a transient failure (CIMD-03 6.1).
    #[error("the client's metadata document could not be read")]
    #[status(502)]
    Unreachable,
    /// The document was read and is not a valid one for its URL: a terminal failure (CIMD-03 6.1).
    #[error("the client's metadata document is not valid")]
    #[status(400)]
    Invalid,
}

/// An MCP client as its metadata document describes it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct McpClient {
    /// The Client Identifier URL, exactly as the client sent it.
    pub id: String,
    pub name: String,
    pub redirect_uris: Vec<String>,
}

#[derive(Deserialize)]
struct Document {
    client_id: String,
    client_name: String,
    redirect_uris: Vec<String>,
    grant_types: Option<Vec<String>>,
    response_types: Option<Vec<String>>,
    token_endpoint_auth_method: Option<String>,
}

impl McpClient {
    /// Returns the client whose metadata document is at `id`, from the cache or fetched.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] for an `id` that is no Client Identifier URL, a document that
    /// does not arrive and one that is not valid, and the cache's error.
    pub async fn find(id: &str) -> laravel::Result<Self> {
        identifier(id)?;
        let key = format!("mcp-client:{}", index(id));
        if let Some(client) = cache::get::<Self>(&key).await? {
            return Ok(client);
        }
        let answer = outbound::read(CLIENT.get(id).accept_json(), MAX_BYTES, ANSWER_TIME)
            .await
            .map_err(|error| {
                tracing::info!(error = %error, "a client's metadata document could not be read");
                ClientError::Unreachable
            })?;
        // NOTE: CIMD-03 6: any status but 200 is an error, and an error is never cached (6.2).
        if answer.status != StatusCode::OK {
            tracing::info!(
                status = answer.status.as_u16(),
                "a client's metadata document answered with an error"
            );
            return Err(ClientError::Unreachable.into());
        }
        let document = answer.json::<Document>().map_err(|_| ClientError::Invalid)?;
        let client = check(id, document)?;
        if let Some(age) = cache_age(answer.header("cache-control")) {
            cache::put(&key, &client, SignedDuration::from_secs(age)).await?;
        }

        Ok(client)
    }

    /// Returns the registered redirect URI that `uri` matches: exactly, or apart from the port of
    /// a loopback IP literal, which a native client picks anew each time.
    // NOTE: ASVS 5.0 10.4.1; CIMD-03 4.2; draft-ietf-oauth-v2-1-18 8.4.2.
    #[must_use]
    pub fn redirect(&self, uri: &str) -> Option<&str> {
        self.redirect_uris
            .iter()
            .map(String::as_str)
            .find(|registered| *registered == uri || same_but_loopback_port(registered, uri))
    }

    /// Tells whether the client can only be redirected to this device or to an app on it, never
    /// to an https site, which the consent page warns about.
    // NOTE: MCP 2026-07-28 `security-considerations.mdx`, "Localhost Redirect URI Risks".
    #[must_use]
    pub fn local_only(&self) -> bool {
        !self.redirect_uris.iter().any(|uri| uri.starts_with("https://"))
    }

    /// The host of the Client Identifier URL, which the consent page names.
    #[must_use]
    pub fn host(&self) -> String {
        host_of(&self.id)
    }
}

/// Returns the host of a URL, or the scheme of a private-use redirect URI that has none.
#[must_use]
pub fn host_of(uri: &str) -> String {
    Url::parse(uri)
        .ok()
        .map(|url| url.host_str().map_or_else(|| url.scheme().to_owned(), str::to_owned))
        .unwrap_or_default()
}

/// Returns the index a client is kept under: the base64url SHA-256 of its exact URL.
#[must_use]
pub fn index(id: &str) -> String {
    URL_SAFE_NO_PAD.encode(digest(&SHA256, id.as_bytes()))
}

/// Checks that `id` is a Client Identifier URL: https on a host name, a path other than `/`, no
/// credentials, fragment or dot segment.
// NOTE: CIMD-03 section 3; a host name only, so the resolver that refuses special-use addresses
// sees every fetch (an address literal skips it).
fn identifier(id: &str) -> Result<Url, ClientError> {
    let url = Url::parse(id).map_err(|_| ClientError::NotAnIdentifier)?;
    let path = id
        .strip_prefix("https://")
        .and_then(|rest| rest.find('/').map(|at| &rest[at..]))
        .unwrap_or_default();
    let dotted = path.split(['/', '?']).any(|segment| segment == "." || segment == "..");
    if url.scheme() != "https"
        || !matches!(url.host(), Some(Host::Domain(_)))
        || !url.username().is_empty()
        || url.password().is_some()
        || id.contains('#')
        || url.path() == "/"
        || dotted
    {
        return Err(ClientError::NotAnIdentifier);
    }
    Ok(url)
}

/// Checks a fetched document against its URL and what OpenCash supports.
fn check(id: &str, document: Document) -> Result<McpClient, ClientError> {
    let name = document.client_name.trim();
    // NOTE: CIMD-03 4 (client_id equals the URL, simple string comparison), 4.1 (no shared
    // secret), 6 (grant and response types intersect with the server's).
    let supported = |values: &Option<Vec<String>>, wanted: &str| {
        values
            .as_ref()
            .is_none_or(|values| values.iter().any(|value| value == wanted))
    };
    let valid = document.client_id == id
        && !name.is_empty()
        && name.chars().count() <= MAX_NAME
        && !document.redirect_uris.is_empty()
        && document.redirect_uris.iter().all(|uri| redirect_uri(uri))
        && supported(&document.grant_types, "authorization_code")
        && supported(&document.response_types, "code")
        && document
            .token_endpoint_auth_method
            .as_deref()
            .is_none_or(|method| method == "none");
    if !valid {
        return Err(ClientError::Invalid);
    }

    Ok(McpClient {
        id: document.client_id,
        name: name.to_owned(),
        redirect_uris: document.redirect_uris,
    })
}

/// Tells whether a registered redirect URI is one OpenCash sends a browser to: https, plain http
/// to the loopback interface, or a private-use scheme named after a reversed domain; never a
/// fragment, and never a scheme such as `javascript:` that runs in OpenCash's own page.
// NOTE: draft-ietf-oauth-v2-1-18 2.3.1 (no fragment), 8.4.2 (loopback), 8.4.3 (reverse-domain
// private-use schemes); CIMD-03 10.7 (only known and supported URI schemes).
fn redirect_uri(uri: &str) -> bool {
    let Ok(url) = Url::parse(uri) else {
        return false;
    };
    if url.fragment().is_some() || !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    match url.scheme() {
        "https" => url.host().is_some(),
        "http" => url.host().is_some_and(|host| loopback(&host)),
        scheme => scheme.contains('.'),
    }
}

fn loopback(host: &Host<&str>) -> bool {
    match host {
        Host::Domain(name) => name.eq_ignore_ascii_case("localhost"),
        Host::Ipv4(address) => *address == Ipv4Addr::LOCALHOST,
        Host::Ipv6(address) => *address == Ipv6Addr::LOCALHOST,
    }
}

fn same_but_loopback_port(registered: &str, uri: &str) -> bool {
    let (Ok(registered), Ok(uri)) = (Url::parse(registered), Url::parse(uri)) else {
        return false;
    };
    let literal = matches!(registered.host(), Some(Host::Ipv4(_) | Host::Ipv6(_)));
    registered.scheme() == "http"
        && literal
        && registered.host().is_some_and(|host| loopback(&host))
        && uri.scheme() == "http"
        && uri.host() == registered.host()
        && uri.path() == registered.path()
        && uri.query() == registered.query()
        && uri.fragment().is_none()
}

/// Returns how many seconds a document may be kept from its `Cache-Control` header: none for
/// `no-store` or `no-cache`, its `max-age` up to a day, or five minutes without one.
// NOTE: CIMD-03 6.2: the HTTP cache headers decide, under our own upper bound of a day.
fn cache_age(header: Option<&str>) -> Option<i64> {
    let mut age = MIN_AGE;
    for directive in header.unwrap_or_default().split(',').map(str::trim) {
        let lower = directive.to_ascii_lowercase();
        if lower == "no-store" || lower == "no-cache" {
            return None;
        }
        if let Some(seconds) = lower.strip_prefix("max-age=") {
            age = seconds.trim_matches('"').parse::<i64>().ok()?;
        }
    }
    (age > 0).then_some(age.min(MAX_AGE))
}

#[cfg(test)]
mod tests;
