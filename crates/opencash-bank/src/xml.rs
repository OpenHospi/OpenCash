// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The bounded element tree of a camt.053 file, and the checks of an
//! element's children against a schema sequence.

pub use opencash_xml::El;
use opencash_xml::{Options, Tree, line_of};

use crate::error::{ErrorKind, Location, ReadError};

/// The largest file the reader takes: a year of daily statements of one account fits.
// NOTE: the synthetic bank profiles hold at most 2.2 kB per entry and 2.8 kB per statement
// around them; a vereniging books a few thousand lines a year, so 5,000 lines and 365
// statements come to about 12 MB.
pub const MAX_FILE_BYTES: usize = 16 * 1024 * 1024;

const OPTIONS: Options = Options {
    // camt.053 nests about fifteen levels.
    max_depth: 40,
    // NOTE: OWASP ASVS 5.0 5.2.3 and the XML Security Cheat Sheet: the bank profiles hold one
    // element per 21 bytes or more, so a file of the largest size fits at 16.
    max_elements: MAX_FILE_BYTES / 16,
    // The longest text type of camt.053 is `Max2048Text`.
    max_text_chars: 2048,
    encodings: &["UTF-8"],
    one_namespace: true,
    mixed_content: false,
};

/// A child element the schema sequence allows: its name, and how often it
/// may occur.
pub type Field = (&'static str, u32, u32);

/// An optional element that occurs at most once.
pub const fn opt(name: &'static str) -> Field {
    (name, 0, 1)
}

/// A required element that occurs once.
pub const fn one(name: &'static str) -> Field {
    (name, 1, 1)
}

/// An optional element that may repeat.
pub const fn many(name: &'static str) -> Field {
    (name, 0, u32::MAX)
}

/// The children of an element, sorted onto the fields of its sequence.
pub struct Fields<'t> {
    parent: El<'t>,
    slots: Vec<(&'static str, Vec<El<'t>>)>,
}

/// Reads `input` into a tree.
///
/// # Errors
///
/// Refuses a file over [`MAX_FILE_BYTES`], bytes that are not UTF-8, a
/// character XML 1.0 does not allow, a document type declaration, an
/// undeclared entity, malformed XML, nesting over the depth limit, more
/// elements than the limit, long text, text next to elements, and an element outside the root's
/// namespace.
pub fn parse(input: &[u8]) -> Result<Tree, ReadError> {
    if input.len() > MAX_FILE_BYTES {
        return Err(at_line(1, ErrorKind::TooLarge(MAX_FILE_BYTES)));
    }
    let text = std::str::from_utf8(input).map_err(|error| {
        at_line(
            line_of(input.get(..error.valid_up_to()).unwrap_or_default()),
            ErrorKind::NotUtf8,
        )
    })?;
    Ok(Tree::parse(text, &OPTIONS)?)
}

fn at_line(line: u32, kind: ErrorKind) -> ReadError {
    ReadError {
        location: Location {
            line,
            path: String::new(),
        },
        kind,
    }
}

/// The camt.053 reading of an element of the tree.
pub trait Element<'t> {
    /// Returns `kind` as an error at this element.
    fn error(&self, kind: ErrorKind) -> ReadError;

    /// Returns the text of an element of a simple type.
    ///
    /// # Errors
    ///
    /// Refuses a child element, and any attribute but the ones `allowed`.
    fn value_with(&self, allowed: &[&str]) -> Result<&'t str, ReadError>;

    /// Returns the text of an element of a simple type without attributes.
    ///
    /// # Errors
    ///
    /// Refuses a child element or an attribute.
    fn value(&self) -> Result<&'t str, ReadError> {
        self.value_with(&[])
    }

    /// Sorts the children onto the fields of `sequence`.
    ///
    /// # Errors
    ///
    /// Refuses an attribute, an element the sequence does not name, one out
    /// of order, one repeated more often than allowed, and a missing
    /// required one.
    fn fields(&self, sequence: &[Field]) -> Result<Fields<'t>, ReadError>;

    /// Returns the one child of an XSD choice between `names`.
    ///
    /// # Errors
    ///
    /// Refuses an attribute, no child, a second child, or a child `names`
    /// does not hold.
    fn choice(&self, names: &[Field]) -> Result<El<'t>, ReadError>;
}

impl<'t> Element<'t> for El<'t> {
    fn error(&self, kind: ErrorKind) -> ReadError {
        ReadError {
            location: self.location(),
            kind,
        }
    }

    fn value_with(&self, allowed: &[&str]) -> Result<&'t str, ReadError> {
        if let Some(child) = self.children().next() {
            return Err(child.error(ErrorKind::UnexpectedElement));
        }
        only_attributes(self, allowed)?;
        Ok(self.text())
    }

    fn fields(&self, sequence: &[Field]) -> Result<Fields<'t>, ReadError> {
        only_attributes(self, &[])?;
        let mut slots = vec![Vec::new(); sequence.len()];
        let mut at = 0;
        for child in self.children() {
            let index = sequence
                .iter()
                .position(|(name, _, _)| *name == child.name())
                .ok_or_else(|| child.error(ErrorKind::UnexpectedElement))?;
            if index < at {
                return Err(child.error(ErrorKind::OutOfOrder));
            }
            at = index;
            let (slot, (_, _, max)) = slots
                .get_mut(index)
                .zip(sequence.get(index))
                .ok_or_else(|| child.error(ErrorKind::UnexpectedElement))?;
            if u32::try_from(slot.len()).unwrap_or(u32::MAX) >= *max {
                return Err(child.error(ErrorKind::Repeated));
            }
            slot.push(child);
        }
        for ((name, min, _), slot) in sequence.iter().zip(&slots) {
            if u32::try_from(slot.len()).unwrap_or(u32::MAX) < *min {
                return Err(self.error(ErrorKind::Missing(name)));
            }
        }
        Ok(Fields {
            parent: *self,
            slots: sequence.iter().map(|(name, _, _)| *name).zip(slots).collect(),
        })
    }

    fn choice(&self, names: &[Field]) -> Result<El<'t>, ReadError> {
        let fields = self.fields(names)?;
        let mut present = fields.slots.iter().flat_map(|(_, slot)| slot);
        let first = present.next().copied().ok_or_else(|| {
            self.error(ErrorKind::Missing(
                names.first().map_or("a choice", |(name, _, _)| name),
            ))
        })?;
        if let Some(second) = present.next() {
            return Err(second.error(ErrorKind::UnexpectedElement));
        }
        Ok(first)
    }
}

fn only_attributes(el: &El<'_>, allowed: &[&str]) -> Result<(), ReadError> {
    match el.attributes().find(|(key, _)| !allowed.contains(key)) {
        Some((key, _)) => Err(el.error(ErrorKind::UnexpectedAttribute(key.to_owned()))),
        None => Ok(()),
    }
}

impl<'t> Fields<'t> {
    fn slot(&self, name: &str) -> &[El<'t>] {
        self.slots
            .iter()
            .find(|(field, _)| *field == name)
            .map_or(&[], |(_, slot)| slot.as_slice())
    }

    /// Returns the element `name`, which the sequence requires.
    ///
    /// # Errors
    ///
    /// Returns [`ErrorKind::Missing`] when it is absent.
    pub fn one(&self, name: &'static str) -> Result<El<'t>, ReadError> {
        self.opt(name)
            .ok_or_else(|| self.parent.error(ErrorKind::Missing(name)))
    }

    /// Returns the element `name` if present.
    pub fn opt(&self, name: &str) -> Option<El<'t>> {
        self.slot(name).first().copied()
    }

    /// Returns every element `name`.
    pub fn all(&self, name: &str) -> &[El<'t>] {
        self.slot(name)
    }
}
