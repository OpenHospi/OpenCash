// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use super::as_user;

#[test]
fn the_rekey_url_keeps_host_database_and_tls_and_takes_its_own_user() {
    for (url, expected) in [
        (
            "postgres://opencash:secret@db.example.test:5432/opencash?sslmode=verify-full",
            "postgres://opencash_rekey@db.example.test:5432/opencash?sslmode=verify-full",
        ),
        (
            "postgres://opencash@localhost/opencash?sslmode=verify-full&sslrootcert=/certs/a@b/ca.crt",
            "postgres://opencash_rekey@localhost/opencash?sslmode=verify-full&sslrootcert=/certs/a@b/ca.crt",
        ),
        (
            "postgres://localhost/opencash?user=opencash&password=secret&sslmode=verify-full",
            "postgres://opencash_rekey@localhost/opencash?sslmode=verify-full",
        ),
        (
            "postgres://opencash@localhost/opencash",
            "postgres://opencash_rekey@localhost/opencash",
        ),
    ] {
        assert_eq!(as_user(url, "opencash_rekey"), expected, "{url}");
    }
}
