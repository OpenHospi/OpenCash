// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Euro amounts as whole cents, with checked arithmetic and explicit rounding.
//!
//! [`Cents`] is the signed number every other type is built on. [`Amount`] is
//! the non-negative size of one side of a booking, [`Signed`] pairs it with
//! its [`Side`], and [`Balance`] is the running sum of signed amounts. An
//! overflow is the [`Overflow`] error, never a wrap; division names its
//! rounding and [`Cents::split`] names where the remainder goes.

use std::num::{NonZeroI64, NonZeroU32, NonZeroU64};

use thiserror::Error;

#[cfg(feature = "database")]
mod database;
#[cfg(feature = "serde")]
mod serde;

/// Signals that a result falls outside the range of [`Cents`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the amount is outside the range of i64 cents")]
pub struct Overflow;

/// Signals that a negative number was given where an [`Amount`] was expected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("an amount cannot be negative")]
pub struct NegativeAmount;

/// A signed number of euro cents.
///
/// The range is symmetric, `-i64::MAX..=i64::MAX`, so negating a value never
/// overflows; `i64::MIN` is refused.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Cents(i64);

impl Cents {
    /// Zero cents.
    pub const ZERO: Self = Self(0);
    /// The largest value, `i64::MAX` cents.
    pub const MAX: Self = Self(i64::MAX);
    /// The smallest value, `-i64::MAX` cents.
    pub const MIN: Self = Self(i64::MIN.wrapping_add(1));

    /// Returns `cents` as a value of this type.
    ///
    /// # Errors
    ///
    /// Returns [`Overflow`] for `i64::MIN`, which has no positive counterpart.
    pub const fn new(cents: i64) -> Result<Self, Overflow> {
        if cents == i64::MIN {
            Err(Overflow)
        } else {
            Ok(Self(cents))
        }
    }

    /// Returns the number of cents.
    pub const fn get(self) -> i64 {
        self.0
    }

    /// Writes the cents as decimal euros with a point and no grouping, as `-1234.05`.
    pub fn decimal(self) -> String {
        self.grouped(None, '.')
    }

    /// Writes the cents as euros with `thousands` between each group of three euro digits, if
    /// any, and `point` before the two cent digits, as `-1.234,05` with `.` and `,`.
    pub fn grouped(self, thousands: Option<char>, point: char) -> String {
        let sign = if self.0 < 0 { "-" } else { "" };
        let magnitude = self.0.unsigned_abs();
        let whole = magnitude.wrapping_div(100).to_string();
        let mut euros = String::with_capacity(whole.len().saturating_mul(2));
        for (index, digit) in whole.chars().enumerate() {
            if let Some(separator) = thousands
                && index > 0
                && whole.len().saturating_sub(index).is_multiple_of(3)
            {
                euros.push(separator);
            }
            euros.push(digit);
        }

        format!("{sign}{euros}{point}{:02}", magnitude.wrapping_rem(100))
    }

    /// Adds `rhs`.
    ///
    /// # Errors
    ///
    /// Returns [`Overflow`] when the sum leaves the range.
    pub const fn checked_add(self, rhs: Self) -> Result<Self, Overflow> {
        match self.0.checked_add(rhs.0) {
            Some(sum) => Self::new(sum),
            None => Err(Overflow),
        }
    }

    /// Subtracts `rhs`.
    ///
    /// # Errors
    ///
    /// Returns [`Overflow`] when the difference leaves the range.
    pub const fn checked_sub(self, rhs: Self) -> Result<Self, Overflow> {
        match self.0.checked_sub(rhs.0) {
            Some(difference) => Self::new(difference),
            None => Err(Overflow),
        }
    }

    /// Returns the value with its sign flipped.
    #[must_use]
    pub const fn negated(self) -> Self {
        // NOTE: no specification governs this: our own design. The range
        // excludes i64::MIN, so the negation is exact and never wraps.
        Self(self.0.wrapping_neg())
    }

    /// Returns the size of the value, without its sign.
    pub const fn magnitude(self) -> Amount {
        Amount(Self(self.0.wrapping_abs()))
    }

    /// Divides by `divisor` and rounds a half cent away from zero.
    ///
    /// `250 / 100` is 3 and `-250 / 100` is -3, so the result of a negative
    /// dividend mirrors the positive one.
    ///
    /// # Errors
    ///
    /// Returns [`Overflow`] when the quotient leaves the range, which only a
    /// value outside the range could cause.
    pub const fn div_round_half_away_from_zero(self, divisor: NonZeroI64) -> Result<Self, Overflow> {
        let divisor = divisor.get();
        let (Some(quotient), Some(remainder)) = (self.0.checked_div(divisor), self.0.checked_rem(divisor)) else {
            return Err(Overflow);
        };
        let remainder = remainder.unsigned_abs();
        // The remainder is at least half the divisor when it is no smaller
        // than what is left of the divisor; that form cannot overflow.
        if remainder == 0 || remainder < divisor.unsigned_abs().saturating_sub(remainder) {
            return Self::new(quotient);
        }
        let away_from_zero = if (self.0 < 0) == (divisor < 0) { 1 } else { -1 };
        match quotient.checked_add(away_from_zero) {
            Some(rounded) => Self::new(rounded),
            None => Err(Overflow),
        }
    }

    /// Rounds ten-thousandths of a euro to cents, half a cent away from zero.
    ///
    /// 31 450 ten-thousandths is 315 cents and -31 449 is -314.
    // NOTE: no specification governs this: our own design. A hundredth of any i64 lies far inside
    // the range, so the rounded quotient never overflows.
    pub const fn from_ten_thousandths(ten_thousandths: i64) -> Self {
        let quotient = ten_thousandths.wrapping_div(100);
        Self(match ten_thousandths.wrapping_rem(100) {
            50.. => quotient.wrapping_add(1),
            ..=-50 => quotient.wrapping_sub(1),
            _ => quotient,
        })
    }

    /// Splits the value into `parts` values that sum to it exactly.
    ///
    /// Every part is the value divided by `parts`, truncated toward zero. The
    /// remainder goes one cent at a time to the first parts, so 100 cents in
    /// three parts is 34, 33, 33 and -100 cents is -34, -33, -33.
    pub fn split(self, parts: NonZeroU32) -> Split {
        let parts = NonZeroU64::from(parts);
        let magnitude = self.0.unsigned_abs();
        let (quotient, remainder) = (magnitude / parts, magnitude % parts);
        // NOTE: no specification governs this: our own design. The range
        // excludes i64::MIN, so every magnitude fits an i64, and a remainder
        // exists only when the quotient is below the magnitude.
        let signed = |magnitude: u64| {
            let cents = magnitude.cast_signed();
            if self.0 < 0 { cents.wrapping_neg() } else { cents }
        };
        Split {
            part: signed(quotient),
            part_with_remainder: signed(quotient.saturating_add(1)),
            with_remainder: remainder,
            without_remainder: parts.get().saturating_sub(remainder),
        }
    }
}

/// Reads `whole` and `fraction`, two runs of ASCII digits, as a whole number of units of
/// 10<sup>-places</sup>: `12` and `5` at four places is 125 000, and an empty `whole` is zero.
///
/// Returns `None` for another character, a fraction longer than `places`, or a value beyond
/// `i64`. The caller checks the sign and the rest of its own grammar first.
pub fn scaled(whole: &str, fraction: &str, places: usize) -> Option<i64> {
    let padding = places.checked_sub(fraction.len())?;
    whole
        .bytes()
        .chain(fraction.bytes())
        .chain(std::iter::repeat_n(b'0', padding))
        .try_fold(0_i64, |value, byte| {
            let digit = i64::from(char::from(byte).to_digit(10)?);
            value.checked_mul(10)?.checked_add(digit)
        })
}

/// The parts of [`Cents::split`], those with a remainder cent first.
#[derive(Debug, Clone)]
pub struct Split {
    part: i64,
    part_with_remainder: i64,
    with_remainder: u64,
    without_remainder: u64,
}

impl Iterator for Split {
    type Item = Cents;

    fn next(&mut self) -> Option<Cents> {
        if let Some(left) = self.with_remainder.checked_sub(1) {
            self.with_remainder = left;
            Some(Cents(self.part_with_remainder))
        } else if let Some(left) = self.without_remainder.checked_sub(1) {
            self.without_remainder = left;
            Some(Cents(self.part))
        } else {
            None
        }
    }
}

/// The side of a booking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    /// Debet.
    Debit,
    /// Credit.
    Credit,
}

impl Side {
    /// Returns the other side.
    #[must_use]
    pub const fn opposite(self) -> Self {
        match self {
            Self::Debit => Self::Credit,
            Self::Credit => Self::Debit,
        }
    }
}

/// A non-negative number of euro cents: the size of one side of a booking.
///
/// An amount has no arithmetic operators. A sum of bookings is a [`Balance`],
/// so adding two amounts without saying on which side they stand does not
/// compile:
///
/// ```compile_fail
/// use opencash_money::Amount;
///
/// let fee = Amount::new(1_250).unwrap();
/// let total = fee + fee;
/// ```
///
/// The same lines without the addition compile:
///
/// ```
/// use opencash_money::Amount;
///
/// let fee = Amount::new(1_250).unwrap();
/// assert_eq!(fee.get(), 1_250);
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Amount(Cents);

impl Amount {
    /// Zero cents.
    pub const ZERO: Self = Self(Cents::ZERO);

    /// Returns `cents` as an amount.
    ///
    /// # Errors
    ///
    /// Returns [`NegativeAmount`] when `cents` is below zero.
    pub const fn new(cents: i64) -> Result<Self, NegativeAmount> {
        if cents < 0 {
            Err(NegativeAmount)
        } else {
            Ok(Self(Cents(cents)))
        }
    }

    /// Returns the number of cents.
    pub const fn get(self) -> i64 {
        self.0.0
    }

    /// Returns the amount as signed cents.
    pub const fn cents(self) -> Cents {
        self.0
    }
}

impl TryFrom<Cents> for Amount {
    type Error = NegativeAmount;

    fn try_from(cents: Cents) -> Result<Self, NegativeAmount> {
        Self::new(cents.0)
    }
}

/// An amount booked on a side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Signed {
    /// The side the amount is booked on.
    pub side: Side,
    /// The size of the booking.
    pub amount: Amount,
}

impl Signed {
    /// Returns `amount` booked on `side`.
    pub const fn new(side: Side, amount: Amount) -> Self {
        Self { side, amount }
    }

    /// Returns the booking as cents, debit positive and credit negative.
    pub const fn cents(self) -> Cents {
        match self.side {
            Side::Debit => self.amount.0,
            Side::Credit => self.amount.0.negated(),
        }
    }
}

/// The running sum of signed amounts, debit positive and credit negative.
///
/// The bookings of a journal entry balance when their [`Balance`] is zero.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Balance(Cents);

impl Balance {
    /// The balance of no bookings.
    pub const ZERO: Self = Self(Cents::ZERO);

    /// Adds one booking to the balance.
    ///
    /// # Errors
    ///
    /// Returns [`Overflow`] when the balance leaves the range of [`Cents`].
    pub const fn checked_post(self, booking: Signed) -> Result<Self, Overflow> {
        match self.0.checked_add(booking.cents()) {
            Ok(sum) => Ok(Self(sum)),
            Err(overflow) => Err(overflow),
        }
    }

    /// Returns whether debits and credits are equal.
    pub const fn is_zero(self) -> bool {
        self.0.0 == 0
    }

    /// Returns the side the balance stands on, or `None` when it is zero.
    pub const fn side(self) -> Option<Side> {
        match self.0.0 {
            0 => None,
            1.. => Some(Side::Debit),
            _ => Some(Side::Credit),
        }
    }

    /// Returns the size of the balance, without its side.
    pub const fn amount(self) -> Amount {
        self.0.magnitude()
    }

    /// Returns the balance as cents, debit positive and credit negative.
    pub const fn cents(self) -> Cents {
        self.0
    }
}
