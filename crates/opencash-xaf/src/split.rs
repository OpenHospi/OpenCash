// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! An audit file split over a first file and continuation files, joined back into one.

use std::borrow::Cow;

use thiserror::Error;

use crate::tree::MAX_FILE_BYTES;

/// Why the parts of a split audit file do not join.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SplitError {
    /// Every part is a continuation file.
    #[error("no first file")]
    NoFirst,
    /// More than one part has no `Vervolgbestand x van y` comment.
    #[error("more than one first file")]
    TwoFirst,
    /// The continuation files name different totals `y`.
    #[error("the continuation files name different totals")]
    Totals,
    /// A continuation file numbered outside 2 to its total.
    #[error("continuation file {0} is outside 2 to its total")]
    OutOfRange(u32),
    /// Two parts carry the same number.
    #[error("continuation file {0} is given twice")]
    Twice(u32),
    /// A number from 2 to the total has no part.
    #[error("continuation file {0} is missing")]
    Missing(u32),
    /// The parts together are larger than the reader takes.
    #[error("the parts together are larger than {0} bytes")]
    TooLarge(usize),
}

/// Joins a first file and its continuation files into one audit file, the continuations in the
/// order of their numbers and without their `Vervolgbestand` comment. One part comes back as it is.
///
/// # Errors
///
/// Returns a [`SplitError`] when the parts are not one first file with the continuation files 2 to
/// `y` once each, or when together they are larger than [`MAX_FILE_BYTES`].
// NOTE: Toelichting XML Auditfile Financieel 4.0, 1.4 "Opdelen in meerdere bestanden", optie 1:
// only whole transactions move to files 2 to N, each opening with the comment "Vervolgbestand x van
// y"; the names count from 2 for the first continuation, so y counts the first file too.
pub fn join<'a>(parts: &[&'a [u8]]) -> Result<Cow<'a, [u8]>, SplitError> {
    let mut first = None;
    let mut continuations = Vec::with_capacity(parts.len().saturating_sub(1));
    for part in parts {
        match continuation(part) {
            Some(numbered) => continuations.push(numbered),
            None if first.is_some() => return Err(SplitError::TwoFirst),
            None => first = Some(*part),
        }
    }
    let first = first.ok_or(SplitError::NoFirst)?;
    let Some(total) = continuations.first().map(|part| part.total) else {
        return Ok(Cow::Borrowed(first));
    };
    if continuations.iter().any(|part| part.total != total) {
        return Err(SplitError::Totals);
    }
    if let Some(part) = continuations.iter().find(|part| !(2..=total).contains(&part.number)) {
        return Err(SplitError::OutOfRange(part.number));
    }
    continuations.sort_by_key(|part| part.number);
    let twice = continuations.windows(2).find_map(|pair| match pair {
        [one, other] if one.number == other.number => Some(one.number),
        _ => None,
    });
    if let Some(number) = twice {
        return Err(SplitError::Twice(number));
    }
    if let Some(missing) = (2..=total).find(|number| continuations.iter().all(|part| part.number != *number)) {
        return Err(SplitError::Missing(missing));
    }

    let size = continuations
        .iter()
        .fold(first.len(), |size, part| size.saturating_add(part.rest.len()));
    if size > MAX_FILE_BYTES {
        return Err(SplitError::TooLarge(MAX_FILE_BYTES));
    }
    let mut joined = Vec::with_capacity(size);
    joined.extend_from_slice(first);
    for part in continuations {
        joined.extend_from_slice(part.rest);
    }

    Ok(Cow::Owned(joined))
}

/// A continuation file: its number, the total and what follows its comment.
struct Numbered<'a> {
    number: u32,
    total: u32,
    rest: &'a [u8],
}

/// Reads the `<!-- Vervolgbestand x van y -->` comment on the first line of `part`, if it has one.
fn continuation(part: &[u8]) -> Option<Numbered<'_>> {
    let part = part.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(part);
    let start = part.iter().position(|byte| *byte != b' ' && *byte != b'\t')?;
    let (_, from_comment) = part.split_at(start);
    let inner = from_comment.strip_prefix(b"<!--")?;
    let end = inner.windows(3).position(|window| window == b"-->")?;
    let (text, after) = inner.split_at(end);
    let after = after.strip_prefix(b"-->")?;
    let text = std::str::from_utf8(text).ok()?;
    let mut words = text.split_ascii_whitespace();
    let (Some("Vervolgbestand"), Some(number), Some("van"), Some(total), None) =
        (words.next(), words.next(), words.next(), words.next(), words.next())
    else {
        return None;
    };
    // A line that holds only the comment goes with its line break.
    let rest = match after.iter().position(|byte| *byte == b'\n') {
        Some(newline) => {
            let (line, next) = after.split_at(newline);
            if line.iter().all(u8::is_ascii_whitespace) {
                next.strip_prefix(b"\n").unwrap_or(next)
            } else {
                after
            }
        }
        None => after,
    };

    Some(Numbered {
        number: number.parse().ok()?,
        total: total.parse().ok()?,
        rest,
    })
}
