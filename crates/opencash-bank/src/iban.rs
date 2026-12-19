// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The International Bank Account Number of ISO 13616.

use std::fmt;

use thiserror::Error;

/// An IBAN in its electronic format: upper case, no spaces, with a valid
/// ISO 7064 MOD 97-10 check.
///
/// The length is checked against the `IBAN2007Identifier` pattern of the
/// ISO 20022 schemas (5 to 34 characters), and a Dutch IBAN against its
/// entry in the SWIFT IBAN Registry.
/// `Debug` shows only the last four characters, so an IBAN never reaches a
/// log whole.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Iban(Box<str>);

/// The last four characters of an IBAN, the only part a refusal shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaskedIban(String);

/// Why a text is not an IBAN.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum IbanError {
    /// The text is shorter than 5 or longer than 34 characters, or a Dutch
    /// IBAN is not 18.
    #[error("IBAN {0} has the wrong length")]
    Length(MaskedIban),
    /// The country code is not two capitals, the check digits not two
    /// digits, the rest not letters and digits, or a Dutch BBAN not four
    /// letters and ten digits.
    #[error("IBAN {0} is not in the electronic format")]
    Format(MaskedIban),
    /// The ISO 7064 MOD 97-10 check fails.
    #[error("IBAN {0} has wrong check digits")]
    CheckDigits(MaskedIban),
}

impl Iban {
    /// Parses an IBAN in its electronic format; a lower-case letter after
    /// the check digits is taken as its capital, as the schema pattern allows.
    ///
    /// # Errors
    ///
    /// Returns an [`IbanError`] that shows only the last four characters.
    pub fn parse(text: &str) -> Result<Self, IbanError> {
        let masked = || MaskedIban::of(text);
        if !(5..=34).contains(&text.len()) {
            return Err(IbanError::Length(masked()));
        }
        let bytes = text.as_bytes();
        let well_formed = bytes.iter().enumerate().all(|(position, byte)| match position {
            0 | 1 => byte.is_ascii_uppercase(),
            2 | 3 => byte.is_ascii_digit(),
            _ => byte.is_ascii_alphanumeric(),
        });
        if !well_formed {
            return Err(IbanError::Format(masked()));
        }
        let iban = text.to_ascii_uppercase();
        // NOTE: SWIFT IBAN Registry, entry NL (the TXT release of 2026-12-17,
        // docs/specs/iban-registry/PROVENANCE.md): "IBAN length" 18, "BBAN
        // structure" 4!a10!n, a bank code of four capitals and ten digits.
        if let Some(bban) = iban.strip_prefix("NL").and_then(|rest| rest.get(2..)) {
            if iban.len() != 18 {
                return Err(IbanError::Length(masked()));
            }
            let structured = bban.split_at_checked(4).is_some_and(|(bank, account)| {
                bank.bytes().all(|byte| byte.is_ascii_uppercase()) && account.bytes().all(|byte| byte.is_ascii_digit())
            });
            if !structured {
                return Err(IbanError::Format(masked()));
            }
        }
        // NOTE: ISO 13616-1 clause 6 and ISO 7064 MOD 97-10: the check digits run
        // from 02 to 98, and the number, rotated by four, leaves 1 modulo 97.
        let check_digits = iban.get(2..4).and_then(|digits| digits.parse::<u8>().ok());
        if !matches!(check_digits, Some(2..=98)) || mod97(&iban) != Some(1) {
            return Err(IbanError::CheckDigits(masked()));
        }
        Ok(Self(iban.into_boxed_str()))
    }

    /// Returns the IBAN in its electronic format, for storage under encryption.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns the bank code of a Dutch IBAN, its four capitals after the
    /// check digits (`INGB`, `RABO`), or `None` for another country.
    pub fn dutch_bank_code(&self) -> Option<&str> {
        self.0.strip_prefix("NL")?.get(2..6)
    }

    /// Returns the last four characters.
    pub fn masked(&self) -> MaskedIban {
        MaskedIban::of(&self.0)
    }
}

impl fmt::Debug for Iban {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Iban({})", self.masked())
    }
}

impl MaskedIban {
    /// Keeps the last four characters of `text`, with anything other than a
    /// letter or a digit shown as `?`.
    pub fn of(text: &str) -> Self {
        let tail = text.chars().rev().take(4).collect::<Vec<_>>();
        Self(
            tail.into_iter()
                .rev()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '?' })
                .collect(),
        )
    }
}

impl fmt::Display for MaskedIban {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "…{}", self.0)
    }
}

/// The remainder modulo 97 of the IBAN with its first four characters moved
/// to the end and every letter replaced by its number (A = 10 to Z = 35).
fn mod97(iban: &str) -> Option<u32> {
    let (head, tail) = (iban.get(..4)?, iban.get(4..)?);
    tail.chars().chain(head.chars()).try_fold(0_u32, |remainder, c| {
        let value = c.to_digit(36)?;
        let shift = if value < 10 { 10 } else { 100 };
        remainder.checked_mul(shift)?.checked_add(value).map(|n| n % 97)
    })
}
