// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::net::{IpAddr, Ipv6Addr};

use aws_lc_rs::digest::{SHA256, digest};
use laravel::auth::Auth;
use laravel::http::middleware::Throttle;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::config::sign_in::SignInLimits;
use crate::models::User;

/// Limits the sign-in requests of each session and of each client address, with a `429` and
/// `Retry-After` past the limit. A signed-in user is counted per user, a guest per address.
// NOTE: ASVS 5.0 2.4.1 and 6.3.1: anti-automation on sign-in. A client without a session cookie
// gets a new session each time, so the limit per address holds as well.
#[middleware]
pub async fn throttle_sign_in(
    auth: Auth<User>,
    session: Session,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let config = laravel::config();
    let limits = config.section::<SignInLimits>();
    // The cache keeps the key, so it holds a hash of the session id, never the id.
    let session_hash: String = digest(&SHA256, session.id().as_bytes())
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    rate_limit::attempt(
        &format!("sign-in|session:{session_hash}"),
        Limit::per_minute(limits.per_session),
    )
    .await??;

    let throttle = Throttle::per_minute(limits.per_address).bucket("sign-in");
    let throttle = if auth.check().await? {
        throttle
    } else {
        throttle.by(format!("address:{}", network(request.ip())))
    };

    throttle.handle(request, next).await
}

/// Returns the network a client address counts for: a whole IPv4 address, or the /64 of an IPv6
/// address, which one subscriber's line usually holds whole.
// NOTE: RFC 6177 section 3 and RFC 4291 section 2.5.4: an end site gets at least a /64 and picks
// any interface id in it, so a limit per IPv6 address alone counts nothing.
pub fn network(address: IpAddr) -> IpAddr {
    match address.to_canonical() {
        IpAddr::V6(v6) => IpAddr::V6(Ipv6Addr::from_bits(v6.to_bits() & !u128::from(u64::MAX))),
        v4 => v4,
    }
}
