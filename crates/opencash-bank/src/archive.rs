// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Statement files a bank delivers packed in a ZIP file.

use std::io::{Cursor, Read};

use thiserror::Error;
use zip::ZipArchive;

/// The most entries a ZIP file may hold: a year of daily statement files for two accounts, with
/// room to spare.
pub const MAX_ZIP_ENTRIES: usize = 1_000;

/// The most bytes the entries of one ZIP file may unpack to together: twice the
/// [`MAX_FILE_BYTES`](crate::MAX_FILE_BYTES) one statement file may have.
pub const MAX_UNCOMPRESSED_BYTES: u64 = 32 * 1024 * 1024;

/// The longest entry name an error repeats.
const NAME_CHARS: usize = 80;

/// A statement file unpacked from a ZIP file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchivedFile {
    /// The entry's name in the ZIP file, cut to 80 characters, for a message.
    pub name: String,
    /// The unpacked bytes.
    pub bytes: Vec<u8>,
}

/// Why a ZIP file is refused. An entry is named by its name in the ZIP file, cut to 80
/// characters.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ArchiveError {
    /// Not a ZIP file, a damaged one, or one packed with a method the reader does not unpack.
    #[error("not a ZIP file OpenCash unpacks")]
    Damaged,
    /// More entries than [`MAX_ZIP_ENTRIES`].
    #[error("more than {MAX_ZIP_ENTRIES} entries")]
    TooManyEntries,
    /// The entries unpack to more than [`MAX_UNCOMPRESSED_BYTES`].
    #[error("the entries unpack to more than {MAX_UNCOMPRESSED_BYTES} bytes")]
    TooLarge,
    /// An entry protected with a password.
    #[error("the entry {0} is encrypted")]
    Encrypted(String),
    /// An entry whose name is absolute or climbs out of the ZIP file.
    #[error("the entry {0} has a path outside the ZIP file")]
    Path(String),
    /// A symbolic link.
    #[error("the entry {0} is a link")]
    Link(String),
    /// An archive inside the ZIP file.
    #[error("the entry {0} is an archive")]
    Nested(String),
    /// An entry that is no statement file.
    #[error("the entry {0} is no statement file")]
    NotStatement(String),
    /// A ZIP file without a statement file.
    #[error("no statement file")]
    Empty,
}

/// Unpacks the camt.053 files (`.xml`) of a ZIP file, in the order of the ZIP file's directory;
/// folders are passed over.
///
/// # Errors
///
/// Returns an [`ArchiveError`]: the entry count and the sizes the directory states are checked
/// before anything is unpacked, and the bytes actually unpacked are counted against the same limit.
// NOTE: OWASP ASVS 5.0 5.2.3 (the uncompressed size and the number of files are checked before
// unpacking), 5.2.5 (no symbolic links) and 5.3.3 (no path from the archive is used; one that
// leaves the archive is refused).
pub fn unpack_zip(input: &[u8]) -> Result<Vec<ArchivedFile>, ArchiveError> {
    let mut archive = ZipArchive::new(Cursor::new(input)).map_err(|_| ArchiveError::Damaged)?;
    if archive.len() > MAX_ZIP_ENTRIES {
        return Err(ArchiveError::TooManyEntries);
    }
    let mut statements = Vec::new();
    let mut stated = 0_u64;
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index).map_err(|_| ArchiveError::Damaged)?;
        let name = entry.name().map_err(|_| ArchiveError::Damaged)?;
        let shown = shown(&name);
        if entry.is_symlink() {
            return Err(ArchiveError::Link(shown));
        }
        if !safe_path(&name) || entry.enclosed_name().is_none() {
            return Err(ArchiveError::Path(shown));
        }
        if entry.is_dir() {
            continue;
        }
        if entry.encrypted() {
            return Err(ArchiveError::Encrypted(shown));
        }
        match extension(&name).as_deref() {
            Some("xml") => {}
            Some("zip" | "gz" | "tgz" | "tar" | "7z" | "rar" | "bz2" | "xz") => {
                return Err(ArchiveError::Nested(shown));
            }
            _ => return Err(ArchiveError::NotStatement(shown)),
        }
        stated = stated.checked_add(entry.size()).ok_or(ArchiveError::TooLarge)?;
        if stated > MAX_UNCOMPRESSED_BYTES {
            return Err(ArchiveError::TooLarge);
        }
        statements.push((index, shown));
    }
    if statements.is_empty() {
        return Err(ArchiveError::Empty);
    }
    let mut left = MAX_UNCOMPRESSED_BYTES;
    statements
        .into_iter()
        .map(|(index, name)| {
            let entry = archive.by_index(index).map_err(|_| ArchiveError::Damaged)?;
            let mut bytes = Vec::new();
            // One byte over the limit tells a directory that understates a size from one at it.
            entry
                .take(left.saturating_add(1))
                .read_to_end(&mut bytes)
                .map_err(|_| ArchiveError::Damaged)?;
            let read = u64::try_from(bytes.len()).map_err(|_| ArchiveError::TooLarge)?;
            left = left.checked_sub(read).ok_or(ArchiveError::TooLarge)?;
            if is_archive(&bytes) {
                return Err(ArchiveError::Nested(name));
            }
            Ok(ArchivedFile { name, bytes })
        })
        .collect()
}

/// Returns whether a name stays inside the archive on every platform: no absolute path, drive
/// letter, backslash, NUL or `..` part.
fn safe_path(name: &str) -> bool {
    !name.starts_with('/') && !name.contains(['\\', ':', '\0']) && !name.split('/').any(|part| part == "..")
}

/// Returns the extension of a name, in lower case.
fn extension(name: &str) -> Option<String> {
    let file = name.rsplit('/').next()?;
    let (_, extension) = file.rsplit_once('.')?;
    Some(extension.to_ascii_lowercase())
}

/// Returns whether bytes start with the signature of a ZIP, gzip, 7z or RAR archive.
fn is_archive(bytes: &[u8]) -> bool {
    [
        &b"PK\x03\x04"[..],
        b"PK\x05\x06",
        b"\x1f\x8b",
        b"7z\xbc\xaf\x27\x1c",
        b"Rar!\x1a\x07",
    ]
    .iter()
    .any(|signature| bytes.starts_with(signature))
}

/// Cuts a name to the characters an error repeats, without control characters or the `|` an
/// application may use as a separator.
fn shown(name: &str) -> String {
    let mut shown = name
        .chars()
        .filter(|c| !c.is_control() && *c != '|')
        .take(NAME_CHARS)
        .collect::<String>();
    if name
        .chars()
        .filter(|c| !c.is_control() && *c != '|')
        .nth(NAME_CHARS)
        .is_some()
    {
        shown.push('…');
    }
    shown
}
