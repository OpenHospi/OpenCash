// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Reads a customer's issuer over https only, never at a private, loopback, link-local or metadata
//! address, with a timeout and a size cap.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, LazyLock};

use laravel::http::client::reqwest::dns::{Addrs, Name, Resolve, Resolving};
use laravel::http::client::{Client, PendingRequest, reqwest};
use laravel::prelude::*;
use laravel::stream::StreamExt;
use serde::de::DeserializeOwned;

use super::OidcError;

/// The most an issuer's answer may hold; a discovery document or a JWKS is a few kilobytes.
const MAX_BYTES: usize = 64 * 1024;

// NOTE: OWASP SSRF Prevention Cheat Sheet, "Case 2": the address is checked after resolution, by the
// resolver the connection uses, so a second lookup cannot answer differently; no redirect is followed
// and no proxy from the environment is used.
static CLIENT: LazyLock<Client> = LazyLock::new(|| {
    Client::new()
        .timeout(5.seconds())
        .connect_timeout(3.seconds())
        .user_agent("OpenCash")
        .configure_transport(|transport| {
            transport
                .https_only(true)
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .retry(reqwest::retry::never())
                .dns_resolver(Arc::new(PublicOnly))
        })
});

pub(super) fn get(url: &str) -> PendingRequest {
    CLIENT.get(url)
}

pub(super) fn post(url: &str) -> PendingRequest {
    CLIENT.post(url)
}

/// Sends the request and reads a JSON answer of a successful status, within the size cap.
pub(super) async fn json<T: DeserializeOwned>(request: PendingRequest) -> Result<T, OidcError> {
    let (status, body) = answer(request).await?;
    if !(200..300).contains(&status) {
        tracing::info!(status, "an issuer answered with an error");
        return Err(OidcError::Unreachable);
    }

    serde_json::from_slice(&body).map_err(|_| OidcError::Unreachable)
}

/// Sends the request and reads the status and body of the answer, within the size cap.
pub(super) async fn answer(request: PendingRequest) -> Result<(u16, Vec<u8>), OidcError> {
    let response = request.accept_json().stream().await.map_err(|error| {
        tracing::info!(error = %error, "an issuer could not be reached");
        OidcError::Unreachable
    })?;
    let status = response.status().as_u16();
    let mut body = Vec::new();
    let mut chunks = response.chunks();
    while let Some(chunk) = chunks.next().await {
        let chunk = chunk.map_err(|_| OidcError::Unreachable)?;
        if body.len() + chunk.len() > MAX_BYTES {
            return Err(OidcError::Unreachable);
        }
        body.extend_from_slice(&chunk);
    }

    Ok((status, body))
}

/// Resolves a host name and refuses it when any of its addresses is not public.
struct PublicOnly;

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
pub(super) fn is_public(address: IpAddr) -> bool {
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
