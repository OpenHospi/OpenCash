// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The bounded element tree of an audit file.

use std::borrow::Cow;

pub use opencash_xml::{El, Tree};
use opencash_xml::{Options, line_of};

use crate::error::{ErrorKind, Location, XafError};

/// The largest file the reader takes; a year of a vereniging is a few megabytes.
pub const MAX_FILE_BYTES: usize = 32 * 1024 * 1024;

const OPTIONS: Options = Options {
    // An audit file nests eight levels and its XSD 25.
    max_depth: 32,
    // NOTE: OWASP ASVS 5.0 5.2.3 and the XML Security Cheat Sheet: the Belastingdienst's XAF 4.0
    // test file holds one element per 36 bytes, so a file of the largest size fits at 16.
    max_elements: MAX_FILE_BYTES / 16,
    // `TypeString9999` has no limit of its own.
    max_text_chars: 65_536,
    encodings: &["UTF-8", "ISO-8859-1"],
    // The XSD check names the element outside the XAF namespace.
    one_namespace: false,
    // The XSD check refuses text where it allows only elements.
    mixed_content: true,
};

/// Reads `input`, in UTF-8 or the ISO-8859-1 its declaration names, into a tree.
///
/// # Errors
///
/// Refuses a file over [`MAX_FILE_BYTES`], another character set, a character XML 1.0 does
/// not allow, a document type declaration, an undeclared entity, malformed XML, nesting
/// over the depth limit, more elements than the limit and a text over the length limit.
pub fn parse(input: &[u8]) -> Result<Tree, XafError> {
    if input.len() > MAX_FILE_BYTES {
        return Err(at_line(1, ErrorKind::TooLarge(MAX_FILE_BYTES)));
    }
    Ok(Tree::parse(&decode(input)?, &OPTIONS)?)
}

/// The XAF reading of an element of the tree.
pub trait XafElement {
    /// Returns `kind` as an error at this element.
    fn error(&self, kind: ErrorKind) -> XafError;
}

impl XafElement for El<'_> {
    fn error(&self, kind: ErrorKind) -> XafError {
        XafError {
            location: self.location(),
            kind,
        }
    }
}

fn at_line(line: u32, kind: ErrorKind) -> XafError {
    XafError {
        location: Location {
            line,
            path: String::new(),
        },
        kind,
    }
}

/// Returns the text of `input`, which is UTF-8 unless its declaration names ISO-8859-1.
// NOTE: XMLAuditfileFinancieelVersie_4.0_Toelichting section 3.3 allows UTF-8 and ISO-8859-1, in
// which every byte is the code point of the same number.
fn decode(input: &[u8]) -> Result<Cow<'_, str>, XafError> {
    let declared = declared_encoding(input);
    if declared.is_some_and(|name| name.eq_ignore_ascii_case(b"ISO-8859-1")) {
        return Ok(Cow::Owned(input.iter().copied().map(char::from).collect()));
    }
    if declared.is_some_and(|name| !name.eq_ignore_ascii_case(b"UTF-8")) {
        return Err(at_line(1, ErrorKind::Encoding));
    }
    let text = std::str::from_utf8(input).map_err(|error| {
        at_line(
            line_of(input.get(..error.valid_up_to()).unwrap_or_default()),
            ErrorKind::Encoding,
        )
    })?;

    Ok(Cow::Borrowed(text))
}

/// Returns the encoding name of the XML declaration at the start of `input`.
fn declared_encoding(input: &[u8]) -> Option<&[u8]> {
    let input = input.strip_prefix(b"\xef\xbb\xbf").unwrap_or(input);
    let declaration = input.strip_prefix(b"<?xml")?;
    let end = declaration.windows(2).position(|pair| pair == b"?>")?;
    let declaration = declaration.get(..end)?;
    let at = declaration.windows(8).position(|word| word == b"encoding")?;
    let rest = declaration.get(at.checked_add(8)?..)?.trim_ascii_start();
    let rest = rest.strip_prefix(b"=")?.trim_ascii_start();
    let (&quote, rest) = rest.split_first()?;
    let close = rest.iter().position(|&byte| byte == quote)?;

    rest.get(..close)
}
