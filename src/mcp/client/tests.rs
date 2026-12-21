// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use super::{cache_age, identifier, redirect_uri, same_but_loopback_port};

#[test]
fn a_client_identifier_is_https_on_a_host_name_with_a_path() {
    for id in [
        "https://client.example.test/oauth/metadata.json",
        "https://client.example.test:8443/client",
    ] {
        assert!(identifier(id).is_ok(), "{id} was refused");
    }
    for id in [
        "http://client.example.test/client",
        "https://client.example.test/",
        "https://client.example.test",
        "https://127.0.0.1/client",
        "https://[::1]/client",
        "https://10.0.0.1/client",
        "https://user:secret@client.example.test/client",
        "https://client.example.test/client#part",
        "https://client.example.test/a/../client",
        "https://client.example.test/./client",
        "client.example.test/client",
        "javascript:alert(1)",
    ] {
        assert!(identifier(id).is_err(), "{id} passed");
    }
}

#[test]
fn a_redirect_uri_is_https_or_loopback_http() {
    for uri in [
        "https://client.example.test/callback",
        "http://127.0.0.1:3000/callback",
        "http://[::1]/callback",
        "http://localhost:8080/callback",
    ] {
        assert!(redirect_uri(uri), "{uri} was refused");
    }
    for uri in [
        "http://client.example.test/callback",
        "https://client.example.test/callback#fragment",
        "javascript:alert(document.cookie)",
        "data:text/html,hi",
        "myapp://callback",
        // NOTE: MCP 2026-07-28 security considerations: every redirect URI is localhost or https.
        "com.example.app:/callback",
        "test.example.client:/callback",
        "file:///etc/passwd",
    ] {
        assert!(!redirect_uri(uri), "{uri} passed");
    }
}

#[test]
fn only_a_loopback_ip_literal_may_change_its_port() {
    assert!(same_but_loopback_port(
        "http://127.0.0.1/callback",
        "http://127.0.0.1:51004/callback"
    ));
    assert!(same_but_loopback_port(
        "http://[::1]:3000/callback",
        "http://[::1]:61023/callback"
    ));
    assert!(!same_but_loopback_port(
        "http://localhost/callback",
        "http://localhost:51004/callback"
    ));
    assert!(!same_but_loopback_port(
        "http://127.0.0.1/callback",
        "http://127.0.0.1:51004/other"
    ));
    assert!(!same_but_loopback_port(
        "https://client.example.test/callback",
        "https://client.example.test:444/callback"
    ));
}

#[test]
fn the_cache_follows_the_headers_within_a_day() {
    assert_eq!(cache_age(None), Some(300));
    assert_eq!(cache_age(Some("public, max-age=600")), Some(600));
    assert_eq!(cache_age(Some("max-age=604800")), Some(86_400));
    assert_eq!(cache_age(Some("no-store")), None);
    assert_eq!(cache_age(Some("max-age=60, no-cache")), None);
    assert_eq!(cache_age(Some("max-age=0")), None);
}
