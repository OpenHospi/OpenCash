// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use super::fetchable;

#[test]
fn fetches_a_crl_only_over_http_or_https_on_the_default_port_at_a_host_name() {
    for allowed in [
        "http://crl.example.test/seals.crl",
        "https://crl.example.test/seals.crl",
        "http://crl.example.test:80/seals.crl",
        "https://crl.example.test:443/seals.crl",
    ] {
        assert!(fetchable(allowed), "{allowed} was refused");
    }
    for refused in [
        "http://127.0.0.1/seals.crl",
        "http://[::1]/seals.crl",
        "http://169.254.169.254/latest/meta-data",
        "http://crl.example.test:8080/seals.crl",
        "http://crl.example.test:443/seals.crl",
        "https://crl.example.test:80/seals.crl",
        "ldap://crl.example.test/cn=CA?certificateRevocationList",
        "ftp://crl.example.test/seals.crl",
        "file:///etc/passwd",
        "http://user:secret@crl.example.test/seals.crl",
        "no address",
    ] {
        assert!(!fetchable(refused), "{refused} was fetched");
    }
}
