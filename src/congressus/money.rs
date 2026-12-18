// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Amounts as Congressus states them: euros with up to four decimals.

use std::fmt;

use serde::de::{self, Deserializer};
use serde::ser::{self, Serializer};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

/// An amount in ten-thousandths of a euro, read exactly from the JSON number Congressus sends.
// NOTE: Congressus API v30, "Responses": "Monetary amounts are JSON numbers in euros with up to
// four decimals … Read them into a decimal type rather than a binary float".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Euros(i64);

/// Why a Congressus amount was refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum EurosError {
    /// The value is no JSON number, or a number with an exponent.
    #[error("the amount is no plain JSON number")]
    NotANumber,
    /// The number has more than four decimals.
    #[error("the amount has more than four decimals")]
    TooPrecise,
    /// The number does not fit in ten-thousandths of a euro.
    #[error("the amount is out of range")]
    OutOfRange,
}

impl Euros {
    /// Ten-thousandths in one euro.
    pub const SCALE: i64 = 10_000;

    /// Returns the amount in ten-thousandths of a euro.
    #[must_use]
    pub fn ten_thousandths(self) -> i64 {
        self.0
    }

    /// Returns the amount of `ten_thousandths` of a euro.
    #[must_use]
    pub fn from_ten_thousandths(ten_thousandths: i64) -> Self {
        Self(ten_thousandths)
    }

    /// Reads the literal text of a JSON number, such as `12.3456`.
    ///
    /// # Errors
    ///
    /// Returns an [`EurosError`] for anything else than an optional minus, digits without a
    /// leading zero, and at most four decimals.
    pub fn parse(literal: &str) -> Result<Self, EurosError> {
        let (negative, unsigned) = match literal.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, literal),
        };
        let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
        let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
        // NOTE: RFC 8259 section 6: an integer part has no leading zero, a fraction at least one digit.
        if !digits(whole) || (whole.len() > 1 && whole.starts_with('0')) {
            return Err(EurosError::NotANumber);
        }
        if unsigned.contains('.') && !digits(fraction) {
            return Err(EurosError::NotANumber);
        }
        if fraction.len() > 4 {
            return Err(EurosError::TooPrecise);
        }
        let padded = format!("{fraction:0<4}");
        let euros: i64 = whole.parse().map_err(|_| EurosError::OutOfRange)?;
        let parts: i64 = padded.parse().map_err(|_| EurosError::NotANumber)?;
        let magnitude = euros
            .checked_mul(Self::SCALE)
            .and_then(|whole| whole.checked_add(parts))
            .ok_or(EurosError::OutOfRange)?;

        Ok(Self(if negative { -magnitude } else { magnitude }))
    }

    /// Returns the sum, or none on overflow.
    #[must_use]
    pub fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }

    /// Returns the amount times `quantity`, or none on overflow.
    #[must_use]
    pub fn checked_mul(self, quantity: i64) -> Option<Self> {
        self.0.checked_mul(quantity).map(Self)
    }
}

impl fmt::Display for Euros {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let magnitude = self.0.unsigned_abs();
        let scale = Self::SCALE.unsigned_abs();
        write!(f, "{sign}{}.{:04}", magnitude / scale, magnitude % scale)
    }
}

/// Writes the amount as the JSON number in euros it was read from, so it reads back the same.
impl Serialize for Euros {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        RawValue::from_string(self.to_string())
            .map_err(ser::Error::custom)?
            .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Euros {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = Box::<RawValue>::deserialize(deserializer)?;
        Self::parse(raw.get()).map_err(de::Error::custom)
    }
}
