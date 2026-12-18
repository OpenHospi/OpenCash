// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The ZIP files a bank delivers: each statement file is unpacked, and every
//! entry OWASP ASVS 5.0 V5 warns about is refused by name.

use std::io::{Cursor, Write};

use opencash_bank::{ArchiveError, MAX_UNCOMPRESSED_BYTES, MAX_ZIP_ENTRIES, read_camt053, unpack_zip};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::{DAILY, MULTI_ACCOUNT};

/// A ZIP file of `(name, bytes)` entries, deflated.
fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .large_file(true);
    for (name, bytes) in entries {
        writer.start_file(*name, options).unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn unpacks_every_statement_file_in_order_and_passes_folders_over() {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    writer.add_directory("afschriften/", options).unwrap();
    for (name, xml) in [("afschriften/1.xml", DAILY), ("afschriften/2.XML", MULTI_ACCOUNT)] {
        writer.start_file(name, options).unwrap();
        writer.write_all(xml.as_bytes()).unwrap();
    }
    let files = unpack_zip(&writer.finish().unwrap().into_inner()).unwrap();
    let names = files.iter().map(|file| file.name.as_str()).collect::<Vec<_>>();
    assert_eq!(names, ["afschriften/1.xml", "afschriften/2.XML"]);
    assert_eq!(files[0].bytes, DAILY.as_bytes());
    for file in &files {
        read_camt053(&file.bytes).unwrap();
    }
}

#[test]
fn refuses_an_entry_that_is_no_statement_file_by_name() {
    let input = zip(&[("1.xml", DAILY.as_bytes()), ("leesmij.txt", b"tekst")]);
    assert_eq!(
        unpack_zip(&input),
        Err(ArchiveError::NotStatement("leesmij.txt".into()))
    );
}

#[test]
fn refuses_an_archive_in_the_archive() {
    let inner = zip(&[("1.xml", DAILY.as_bytes())]);
    for name in ["binnen.zip", "binnen.tar", "binnen.gz", "binnen.7z"] {
        assert_eq!(
            unpack_zip(&zip(&[(name, &inner)])),
            Err(ArchiveError::Nested(name.into()))
        );
    }
    // A ZIP file named as a statement is caught by its signature.
    assert_eq!(
        unpack_zip(&zip(&[("vermomd.xml", &inner)])),
        Err(ArchiveError::Nested("vermomd.xml".into()))
    );
}

#[test]
fn refuses_an_encrypted_entry() {
    // NOTE: APPNOTE.TXT 4.4.4: bit 0 of the general purpose flag marks an
    // encrypted entry, in the local and the central header alike.
    let mut input = zip(&[("1.xml", DAILY.as_bytes())]);
    for (signature, offset) in [(b"PK\x03\x04", 6), (b"PK\x01\x02", 8)] {
        let at = input.windows(4).position(|window| window == signature).unwrap();
        input[at + offset] |= 1;
    }
    assert_eq!(unpack_zip(&input), Err(ArchiveError::Encrypted("1.xml".into())));
}

#[test]
fn refuses_a_name_that_leaves_the_archive() {
    // NOTE: OWASP ASVS 5.0 5.3.3: zip slip.
    for name in ["../1.xml", "a/../../1.xml", "/etc/1.xml", "a\\..\\1.xml", "C:/1.xml"] {
        assert_eq!(
            unpack_zip(&zip(&[(name, DAILY.as_bytes())])),
            Err(ArchiveError::Path(name.into())),
            "{name}"
        );
    }
}

#[test]
fn refuses_a_symbolic_link() {
    // NOTE: OWASP ASVS 5.0 5.2.5.
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    writer
        .add_symlink("1.xml", "/etc/passwd", SimpleFileOptions::default())
        .unwrap();
    let input = writer.finish().unwrap().into_inner();
    assert_eq!(unpack_zip(&input), Err(ArchiveError::Link("1.xml".into())));
}

#[test]
fn refuses_more_entries_than_the_limit() {
    // NOTE: OWASP ASVS 5.0 5.2.3: the number of files is checked before unpacking.
    let names = (0..=MAX_ZIP_ENTRIES).map(|n| format!("{n}.xml")).collect::<Vec<_>>();
    let entries = names.iter().map(|name| (name.as_str(), &b""[..])).collect::<Vec<_>>();
    assert_eq!(unpack_zip(&zip(&entries)), Err(ArchiveError::TooManyEntries));
    let at_limit = &entries[..MAX_ZIP_ENTRIES];
    assert_eq!(unpack_zip(&zip(at_limit)).unwrap().len(), MAX_ZIP_ENTRIES);
}

#[test]
fn refuses_entries_that_unpack_above_the_limit() {
    // NOTE: OWASP ASVS 5.0 5.2.3: a zip bomb; a few hundred kilobytes of
    // deflated zeros that unpack past the limit, alone or together.
    let limit = usize::try_from(MAX_UNCOMPRESSED_BYTES).unwrap();
    let over = vec![0_u8; limit + 1];
    let bomb = zip(&[("1.xml", &over)]);
    assert!(bomb.len() < 1024 * 1024);
    assert_eq!(unpack_zip(&bomb), Err(ArchiveError::TooLarge));
    let half = vec![0_u8; limit / 2 + 1];
    assert_eq!(
        unpack_zip(&zip(&[("1.xml", &half), ("2.xml", &half)])),
        Err(ArchiveError::TooLarge)
    );
}

#[test]
fn refuses_a_damaged_or_empty_zip_file() {
    assert_eq!(unpack_zip(DAILY.as_bytes()), Err(ArchiveError::Damaged));
    let mut cut = zip(&[("1.xml", DAILY.as_bytes())]);
    cut.truncate(cut.len() / 2);
    assert_eq!(unpack_zip(&cut), Err(ArchiveError::Damaged));
    assert_eq!(unpack_zip(&zip(&[])), Err(ArchiveError::Empty));
}

#[test]
fn names_a_long_entry_by_its_first_80_characters() {
    let name = format!("{}.txt", "a".repeat(100));
    let Err(ArchiveError::NotStatement(shown)) = unpack_zip(&zip(&[(&name, b"x")])) else {
        panic!("the entry was taken");
    };
    assert_eq!(shown, format!("{}…", "a".repeat(80)));
}
