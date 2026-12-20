// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The file structure the verifier reads: classic cross-reference tables, without the object
//! streams and cross-reference streams of ISO 32000-1 7.5.7 and 7.5.8.
//!
//! lopdf decodes every object stream and every cross-reference stream while it loads a file, each
//! within its own limit but with no bound on how many, so a small upload could make it inflate
//! gigabytes. A sealed KvK extract uses neither, so a file that does is refused before lopdf reads
//! it, and loading decodes no stream at all.

/// The names that mark an object stream or a cross-reference stream.
const STREAM_STRUCTURE: [&[u8]; 3] = [b"ObjStm", b"XRef", b"XRefStm"];

/// Tells whether `pdf` uses an object stream or a cross-reference stream, or points a
/// cross-reference offset at an object, which lopdf would read as a cross-reference stream
/// whatever its type.
// NOTE: OWASP ASVS 5.0 5.2.3: the uncompressed size of an upload is bounded before it is expanded;
// the check over-refuses rather than miss a stream lopdf would decode.
pub(crate) fn uses_stream_structure(pdf: &[u8]) -> bool {
    // lopdf counts offsets from the header wherever it finds it; ISO 32000-1 7.5.2 puts it first.
    let start = find(pdf, b"%PDF-", 0).unwrap_or(0);
    let Some(body) = pdf.get(start..) else {
        return true;
    };
    let mut at = 0;
    while let Some(slash) = body
        .get(at..)
        .and_then(|rest| rest.iter().position(|byte| *byte == b'/'))
    {
        let Some(name_start) = at.checked_add(slash).and_then(|slash| slash.checked_add(1)) else {
            return true;
        };
        let (name, name_end) = name(body, name_start);
        if STREAM_STRUCTURE.contains(&name.as_slice()) {
            return true;
        }
        if name == b"Prev" && points_at_an_object(body, name_end) {
            return true;
        }
        at = name_end;
    }
    let mut from = 0;
    while let Some(keyword) = find(body, b"startxref", from) {
        let Some(after) = keyword.checked_add(b"startxref".len()) else {
            return true;
        };
        if points_at_an_object(body, after) {
            return true;
        }
        from = after;
    }

    false
}

/// Reads the name that starts at `from`, with its `#xx` escapes decoded (ISO 32000-1 7.3.5), and
/// returns it with the index after it.
fn name(body: &[u8], from: usize) -> (Vec<u8>, usize) {
    let mut decoded = Vec::new();
    let mut at = from;
    while let Some(&byte) = body.get(at).filter(|byte| !ends_a_token(**byte)) {
        let escaped = (byte == b'#')
            .then(|| {
                let high = body.get(at.checked_add(1)?).copied().and_then(hex)?;
                let low = body.get(at.checked_add(2)?).copied().and_then(hex)?;
                high.checked_mul(16)?.checked_add(low)
            })
            .flatten();
        let (value, width) = escaped.map_or((byte, 1), |value| (value, 3));
        decoded.push(value);
        at = at.saturating_add(width);
    }

    (decoded, at)
}

/// Tells whether the offset that follows `from`, as `/Prev` or `startxref` gives it, points at
/// an indirect object. An offset that does not read is counted as one; an indirect reference
/// (`/Prev 12 0 R`, an outline item) is no offset.
fn points_at_an_object(body: &[u8], from: usize) -> bool {
    let at = skip_space(body, from);
    let at = if body.get(at) == Some(&b'+') {
        at.saturating_add(1)
    } else {
        at
    };
    let (Some(offset), after) = integer(body, at) else {
        return true;
    };
    let (second, after_second) = integer(body, skip_space(body, after));
    if second.is_some() && body.get(skip_space(body, after_second)) == Some(&b'R') {
        return false;
    }

    body.get(skip_space(body, offset))
        .is_some_and(|byte| byte.is_ascii_digit())
}

/// Reads the decimal integer at `from` and returns it with the index after it.
fn integer(body: &[u8], from: usize) -> (Option<usize>, usize) {
    let digits = body
        .get(from..)
        .map_or(0, |rest| rest.iter().take_while(|byte| byte.is_ascii_digit()).count());
    let end = from.saturating_add(digits);
    let value = body
        .get(from..end)
        .filter(|digits| !digits.is_empty())
        .and_then(|digits| std::str::from_utf8(digits).ok())
        .and_then(|digits| digits.parse().ok());

    (value, end)
}

/// Skips white-space and comments (ISO 32000-1 7.2.2 and 7.2.3) from `from`.
fn skip_space(body: &[u8], from: usize) -> usize {
    let mut at = from;
    while let Some(&byte) = body.get(at) {
        if byte == b'%' {
            while body.get(at).is_some_and(|byte| *byte != b'\r' && *byte != b'\n') {
                at = at.saturating_add(1);
            }
        } else if is_white_space(byte) {
            at = at.saturating_add(1);
        } else {
            break;
        }
    }

    at
}

/// White-space and delimiters end a name (ISO 32000-1 7.2.2, tables 1 and 2).
fn ends_a_token(byte: u8) -> bool {
    is_white_space(byte) || b"()<>[]{}/%".contains(&byte)
}

fn is_white_space(byte: u8) -> bool {
    b"\0\t\n\x0C\r ".contains(&byte)
}

fn hex(byte: u8) -> Option<u8> {
    char::from(byte).to_digit(16).and_then(|digit| u8::try_from(digit).ok())
}

fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    haystack
        .get(from..)?
        .windows(needle.len())
        .position(|window| window == needle)
        .and_then(|found| found.checked_add(from))
}

#[cfg(test)]
mod tests;
