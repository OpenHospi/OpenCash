// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Tests of the XAF 4.0 and 3.2 structure checks, the writer and the reader.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used,
    reason = "a test indexes what it just asserted and fails loudly on a refusal"
)]

mod read;
mod schema;
mod split;
mod v3_2;
mod write;

use std::sync::LazyLock;

use opencash_xaf::{ErrorKind, XafError, read};

/// The test file of the ODB package XML Auditfile Financieel 4.0.3 as published, vendored with
/// its XSD.
const ODB_PUBLISHED: &str = include_str!(
    "../../../../docs/specs/belastingdienst/odb/XMLAuditfile-Financieel-XAF-v-4.0.3/XAF_4_0_Test_100425.XAF"
);

/// The ODB test file with the btw code of its second line set to one its `vatCodes` define.
// NOTE: XMLAuditfileFinancieel_4.0_FunHie, trLine/vat/vatID: "Verwijzing naar de gedefinieerde VAT
// code"; the published file names VatID, which its vatCodes (VatID01, VatID02) do not define.
static ODB_TEST: LazyLock<String> =
    LazyLock::new(|| edit(ODB_PUBLISHED, "<vatID>VatID</vatID>", "<vatID>VatID01</vatID>"));

/// Returns `xml`, its line ends as LF, with the first `from` replaced by `to`, failing when it is
/// not there.
fn edit(xml: &str, from: &str, to: &str) -> String {
    let xml = xml.replace("\r\n", "\n");
    assert!(xml.contains(from), "the file holds no {from:?}");
    xml.replacen(from, to, 1)
}

/// Reads a file the test expects to be refused, and returns the refusal.
fn refusal(xml: &str) -> XafError {
    read(xml.as_bytes()).expect_err("the reader took a file it must refuse")
}

/// Asserts that `xml` is refused with `kind` at an element path ending in `path_end`.
fn refused_at(xml: &str, kind: ErrorKind, path_end: &str) {
    let error = refusal(xml);
    assert_eq!(error.kind, kind, "{error}");
    assert!(error.location.path.ends_with(path_end), "{error}");
}
