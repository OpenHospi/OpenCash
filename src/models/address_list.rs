// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::errors::Status;

use crate::models::{Person, usable};

/// The people of a pasted list or CSV of e-mail addresses, each address once, in the order given.
#[derive(Debug, PartialEq, Eq)]
pub struct AddressList(Vec<Person>);

/// Why a list of addresses is refused whole.
#[derive(Clone, Copy, Debug, thiserror::Error, Status)]
pub enum ListError {
    /// The list holds no address.
    #[error("the list holds no address")]
    #[status(422)]
    Empty,
    /// A line holds no usable address, a name too long, or a name beside several addresses; the
    /// line counts from 1.
    #[error("line {line} holds no usable address")]
    #[status(422)]
    Malformed { line: usize },
    /// The list holds more addresses than the vereniging may still invite today.
    #[error("only {room} invitations fit today")]
    #[status(422)]
    TooLong { room: u32 },
}

/// The longest name an invitation takes, as the form for one person.
const NAME: usize = 100;

impl AddressList {
    /// Reads a pasted list or the text of a CSV file: one person per line, cells apart by a comma,
    /// a semicolon or a tab. A line's name is its cells without an `@`, or the part of `Naam
    /// <adres>` before the address; a bare address is named by its local part. A first line
    /// without an address is a header. A line may also hold several bare addresses.
    ///
    /// # Errors
    ///
    /// Returns [`ListError::Malformed`] for the first line that holds no usable address, a name
    /// beside several addresses, or a name over 100 characters, and [`ListError::Empty`] without
    /// an address.
    // NOTE: RFC 4180 is followed only as far as a quoted cell; a list is refused whole, never
    // half sent (decision on #995, 2026-12-20).
    pub fn parse(text: &str) -> Result<Self, ListError> {
        let mut people: Vec<Person> = Vec::new();
        let mut seen_line = false;
        for (at, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let first = !seen_line;
            seen_line = true;
            let cells: Vec<&str> = line
                .split([',', ';', '\t'])
                .map(|cell| cell.trim().trim_matches('"').trim())
                .filter(|cell| !cell.is_empty())
                .collect();
            let (addresses, names): (Vec<&str>, Vec<&str>) = cells.into_iter().partition(|cell| cell.contains('@'));
            let malformed = || ListError::Malformed { line: at + 1 };
            if addresses.is_empty() {
                if first {
                    continue;
                }
                return Err(malformed());
            }
            if addresses.len() > 1 && !names.is_empty() {
                return Err(malformed());
            }
            let line_name = names.join(" ");
            for cell in addresses {
                let (own, address) = match cell.split_once('<') {
                    Some((name, rest)) => (
                        name.trim().trim_matches('"').trim(),
                        rest.strip_suffix('>').unwrap_or(rest),
                    ),
                    None => ("", cell),
                };
                let email = address.trim().to_lowercase();
                if !usable(&email) {
                    return Err(malformed());
                }
                let name = [own, line_name.as_str()]
                    .into_iter()
                    .find(|name| !name.is_empty())
                    .or_else(|| email.split('@').next())
                    .unwrap_or_default()
                    .to_owned();
                if name.chars().count() > NAME {
                    return Err(malformed());
                }
                if !people.iter().any(|person| person.email == email) {
                    people.push(Person { name, email });
                }
            }
        }
        if people.is_empty() {
            return Err(ListError::Empty);
        }

        Ok(Self(people))
    }

    /// Returns the people, each address once.
    #[must_use]
    pub fn people(&self) -> &[Person] {
        &self.0
    }
}
