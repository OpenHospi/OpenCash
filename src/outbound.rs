// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! What every call OpenCash makes to another server shares: a body read within a size and a time
//! cap, the shape of an API called with a key or token, and a resolver that refuses an address
//! that is not public.

use std::borrow::Cow;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use laravel::http::client::reqwest::dns::{Addrs, Name, Resolve, Resolving};
use laravel::http::client::reqwest::header::HeaderMap;
use laravel::http::client::{self, Client, PendingRequest, reqwest};
use laravel::prelude::*;
use laravel::stream::StreamExt;
use laravel::task;
use serde::de::DeserializeOwned;

/// Returns a client for an address a customer or an upload chose: it reaches only a public
/// address, follows no redirect, retries nothing and uses no proxy from the environment. The
/// caller sets its timeouts and keeps the client for the life of the process.
// NOTE: OWASP ASVS 5.0 1.3.6 and the OWASP SSRF Prevention Cheat Sheet, "Case 2".
pub fn public_client() -> Client {
    Client::new().user_agent("OpenCash").configure_transport(|transport| {
        transport
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .dns_resolver(Arc::new(PublicOnly))
    })
}

/// An answer read whole, within the cap [`read`] was given.
pub struct Answer {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

impl Answer {
    /// Whether the status is `2xx`.
    #[must_use]
    pub fn successful(&self) -> bool {
        self.status.is_success()
    }

    /// A header's value, if the answer has the header and its value is text.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|value| value.to_str().ok())
    }

    /// The body as text, with invalid UTF-8 replaced.
    #[must_use]
    pub fn text(&self) -> Cow<'_, str> {
        String::from_utf8_lossy(&self.body)
    }

    /// The body read as JSON.
    ///
    /// # Errors
    ///
    /// Returns the error of a body that is not the JSON of `T`.
    pub fn json<T: DeserializeOwned>(&self) -> serde_json::Result<T> {
        serde_json::from_slice(&self.body)
    }
}

/// Why no answer was read.
#[derive(Debug, thiserror::Error)]
pub enum Unanswered {
    #[error(transparent)]
    Unreachable(#[from] client::Error),
    #[error("the answer is longer than {0} bytes")]
    TooLarge(usize),
    #[error("the answer took longer than {0:?}")]
    Slow(Duration),
}

/// Sends `request` and reads its answer, refusing a body of more than `max` bytes as it arrives
/// and an answer that takes longer than `within` in all.
///
/// # Errors
///
/// Returns [`Unanswered::Unreachable`] without an answer, [`Unanswered::TooLarge`] past `max` and
/// [`Unanswered::Slow`] past `within`.
// NOTE: OWASP ASVS 5.0 15.2.2: an answer of another server is bounded in size and in time, so it
// cannot take the memory of the server; a stream's own timeout counts per chunk only.
pub async fn read(request: PendingRequest, max: usize, within: Duration) -> Result<Answer, Unanswered> {
    let reading = async {
        let response = request.stream().await?;
        let status = response.status();
        let headers = response.headers().clone();
        let mut body = Vec::new();
        let mut chunks = response.chunks();
        while let Some(chunk) = chunks.next().await {
            let chunk = chunk?;
            if body.len() + chunk.len() > max {
                return Err(Unanswered::TooLarge(max));
            }
            body.extend_from_slice(&chunk);
        }

        Ok(Answer { status, headers, body })
    };

    task::timeout(within, reading)
        .await
        .map_err(|_| Unanswered::Slow(within))?
}

/// An API OpenCash calls on a vereniging's behalf: its base and the caps its answers are read within.
/// Each provider keeps its own mapping of an error status to its own error.
pub struct Api {
    /// The base URL the paths of [`Api::request`] are relative to.
    pub base: Cow<'static, str>,
    /// The API's own client, such as one with a TLS client certificate; `None` uses the shared one.
    pub client: Option<Client>,
    /// How long OpenCash waits for the answer to start, and for each part of it.
    pub wait: Duration,
    /// The most one answer may hold.
    pub max_bytes: usize,
    /// The longest one answer may take to arrive whole.
    pub within: Duration,
}

impl Api {
    /// Returns a request against the base that asks for JSON; callers add the credentials, the
    /// method and the path, such as `.get("/organizations/me")`.
    pub fn request(&self) -> PendingRequest {
        let base = self.base.as_ref();
        match &self.client {
            Some(client) => client.base_url(base),
            None => client::base_url(base),
        }
        .accept_json()
        .timeout(self.wait)
    }

    /// Sends `request` and reads its answer within the API's caps, whatever its status.
    ///
    /// # Errors
    ///
    /// Returns the provider's error for an [`Unanswered`] request.
    pub async fn send<E: From<Unanswered>>(&self, request: PendingRequest) -> Result<Answer, E> {
        read(request, self.max_bytes, self.within).await.map_err(E::from)
    }
}

/// Resolves a host name and refuses it when any of its addresses is not public.
// NOTE: OWASP SSRF Prevention Cheat Sheet, "Case 2": the address is checked after resolution, by
// the resolver the connection uses, so a second lookup cannot answer differently.
pub struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let addresses: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0)).await?.collect();
            if addresses.is_empty() || !addresses.iter().all(|address| is_public(address.ip())) {
                return Err(format!("{} resolves to an address that is not public", name.as_str()).into());
            }
            let addresses: Addrs = Box::new(addresses.into_iter());

            Ok(addresses)
        })
    }
}

/// Tells whether an address is a public unicast address of the internet.
// NOTE: IANA IPv4 and IPv6 Special-Purpose Address Registries (RFC 6890): private, shared, loopback,
// link-local (the cloud metadata address), documentation, benchmarking, multicast and reserved
// ranges, and IPv6 outside global unicast 2000::/3 or one that embeds an IPv4 address, are refused.
fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => public_v4(v4),
        IpAddr::V6(v6) => public_v6(v6),
    }
}

fn public_v4(address: Ipv4Addr) -> bool {
    let [a, b, c, _] = address.octets();
    !(a == 0
        || a == 10
        || a == 127
        || a >= 224
        || (a == 100 && (64..128).contains(&b))
        || (a == 169 && b == 254)
        || (a == 172 && (16..32).contains(&b))
        || (a == 192 && b == 168)
        || (a == 192 && b == 0 && (c == 0 || c == 2))
        || (a == 192 && b == 88 && c == 99)
        || (a == 198 && (b == 18 || b == 19))
        || (a == 198 && b == 51 && c == 100)
        || (a == 203 && b == 0 && c == 113))
}

fn public_v6(address: Ipv6Addr) -> bool {
    let [first, second, ..] = address.segments();
    // Global unicast only, without documentation 2001:db8::/32, Teredo 2001::/32, the IETF protocol
    // block 2001::/23 and 6to4 2002::/16, which carry or reach other ranges.
    (0x2000..0x4000).contains(&first) && first != 0x2002 && !(first == 0x2001 && (second < 0x0200 || second == 0x0db8))
}

#[cfg(test)]
mod tests;
