// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::net::IpAddr;

use super::is_public;

fn ip(address: &str) -> IpAddr {
    address.parse().expect("an address")
}

#[test]
fn refuses_every_address_that_is_not_public() {
    for address in [
        "0.0.0.0",
        "10.1.2.3",
        "100.64.0.1",
        "127.0.0.1",
        "169.254.169.254",
        "172.16.0.1",
        "172.31.255.255",
        "192.0.0.8",
        "192.0.2.1",
        "192.168.1.1",
        "198.18.0.1",
        "198.51.100.7",
        "203.0.113.9",
        "224.0.0.1",
        "255.255.255.255",
        "::",
        "::1",
        "::ffff:127.0.0.1",
        "::ffff:8.8.8.8",
        "64:ff9b::7f00:1",
        "fc00::1",
        "fd12:3456::1",
        "fe80::1",
        "ff02::1",
        "2001:db8::1",
        "2001::1",
        "2002:7f00:1::1",
    ] {
        assert!(!is_public(ip(address)), "{address} passed as public");
    }
}

#[test]
fn accepts_public_unicast_addresses() {
    for address in ["8.8.8.8", "1.1.1.1", "172.32.0.1", "2a01:4f8::1", "2606:4700::1111"] {
        assert!(is_public(ip(address)), "{address} was refused");
    }
}
