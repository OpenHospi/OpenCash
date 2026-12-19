// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use super::uses_stream_structure;

/// A file whose `startxref` and trailer `/Prev` point at `xref` tables.
const CLASSIC: &[u8] = b"%PDF-1.7\nxref\n0 1\n0000000000 65535 f \ntrailer\n<</Size 1>>\n\
1 0 obj\n<</Type/Outlines/Prev 2 0 R>>\nendobj\n\
xref\n0 1\n0000000000 65535 f \ntrailer\n<</Size 1/Prev 9>>\nstartxref\n103\n%%EOF\n";

#[test]
fn reads_a_file_of_classic_cross_reference_tables() {
    assert!(!uses_stream_structure(CLASSIC));
}

#[test]
fn refuses_object_streams_and_cross_reference_streams_by_name() {
    for marked in [
        &b"%PDF-1.7\n1 0 obj\n<</Type/ObjStm/N 1/First 4>>stream\n"[..],
        b"%PDF-1.7\n1 0 obj\n<</Type /Obj#53tm>>stream\n",
        b"%PDF-1.7\n1 0 obj\n<</Type/XRef/Size 1>>stream\n",
        b"%PDF-1.7\ntrailer\n<</Size 1/XRefStm 40>>\n",
    ] {
        assert!(uses_stream_structure(marked), "{}", String::from_utf8_lossy(marked));
    }
}

#[test]
fn refuses_a_cross_reference_offset_at_an_object() {
    // lopdf reads any stream at a cross-reference offset as a cross-reference stream.
    let at_object = b"%PDF-1.7\n1 0 obj\n<</Length 0>>stream\n\nendstream\nendobj\nstartxref\n9\n%%EOF\n";
    let prev_at_object = b"%PDF-1.7\n1 0 obj\n<<>>\nendobj\ntrailer\n<</Size 2/Prev 9>>\n";
    let prev_behind_a_comment = b"%PDF-1.7\n1 0 obj\n<<>>\nendobj\ntrailer\n<</Prev %x\n 9>>\n";
    let prev_unread = b"%PDF-1.7\ntrailer\n<</Prev /x>>\n";

    for refused in [&at_object[..], prev_at_object, prev_behind_a_comment, prev_unread] {
        assert!(uses_stream_structure(refused), "{}", String::from_utf8_lossy(refused));
    }
}

#[test]
fn counts_offsets_from_the_header() {
    let prefixed = [b"junk".as_slice(), CLASSIC].concat();

    assert!(!uses_stream_structure(&prefixed));
}
