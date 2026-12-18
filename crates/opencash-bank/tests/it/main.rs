// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Tests of the IBAN, the line keys and the camt.053 reader.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used,
    reason = "a test indexes what it just asserted and fails loudly on a refusal"
)]

mod archive;
mod camt053_refusals;
mod camt053_v02;
mod camt053_v08;
mod iban;
mod line_key;
mod pain001;
mod profiles;

use opencash_bank::{BankFile, ErrorKind, ReadError, read_camt053};

const DAILY: &str = include_str!("../fixtures/v02/daily.xml");
const MULTI_ACCOUNT: &str = include_str!("../fixtures/v02/multi-account.xml");
const EMPTY_DAY: &str = include_str!("../fixtures/v02/empty-day.xml");
const PAGE_1: &str = include_str!("../fixtures/v02/page-1.xml");
const PAGE_2: &str = include_str!("../fixtures/v02/page-2.xml");

/// Reads a file the test expects to pass.
fn read(xml: &str) -> BankFile {
    match read_camt053(xml.as_bytes()) {
        Ok(file) => file,
        Err(error) => panic!("refused: {error}"),
    }
}

/// Reads a file the test expects to be refused, and returns the refusal.
fn refusal(xml: &str) -> ReadError {
    read_camt053(xml.as_bytes()).expect_err("the reader took a file it must refuse")
}

/// Returns `xml` with the first `from` replaced by `to`, failing when it is
/// not there.
fn edit(xml: &str, from: &str, to: &str) -> String {
    assert!(xml.contains(from), "the fixture holds no {from:?}");
    xml.replacen(from, to, 1)
}

/// Asserts that `xml` is refused with `kind` at an element path ending in
/// `path_end`.
fn refused_at(xml: &str, kind: ErrorKind, path_end: &str) -> ReadError {
    let error = refusal(xml);
    assert_eq!(error.kind, kind, "{error}");
    assert!(error.location.path.ends_with(path_end), "{error}");
    error
}
