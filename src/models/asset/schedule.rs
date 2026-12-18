// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The arithmetic of the register: straight-line depreciation, the retention date of an asset's
//! documents and the herziening of its btw, on plain values so each rule is tested at its edges.

use std::num::NonZeroI64;

use laravel::time::ToSpan;
use laravel::time::civil::{Date, date};
use opencash_money::{Cents, Overflow};

use crate::rules::{Herziening, OnroerendBewaren};

/// What an asset depreciates: cost minus residual value, of which `before` was written off before
/// its beginbalans, over `months` months that start in the month of `start`.
#[derive(Clone, Copy, Debug)]
pub struct Straight {
    pub depreciable: i64,
    pub before: i64,
    pub start: Date,
    pub months: NonZeroI64,
}

impl Straight {
    /// Sets out an asset taken into use on `in_use_on` for `life_years`, depreciated from the date
    /// of its line, `booked_on`: the same day for a purchase, the first day of the boekjaar for one
    /// from the beginbalans, which keeps only the months its life has left (at least one).
    ///
    /// # Errors
    ///
    /// Returns [`Overflow`] for a life too long to count in months.
    pub fn new(
        depreciable: i64,
        before: i64,
        in_use_on: Date,
        booked_on: Date,
        life_years: i16,
    ) -> Result<Self, Overflow> {
        let life = i64::from(life_years).checked_mul(12).ok_or(Overflow)?;
        let used = month_index(booked_on) - month_index(in_use_on);
        let months = NonZeroI64::new(life.saturating_sub(used).max(1)).ok_or(Overflow)?;

        Ok(Self {
            depreciable,
            before,
            start: booked_on,
            months,
        })
    }

    /// Returns what is written off in all through the month of `through`: `before`, and the rest
    /// spread evenly over the months, rounded to whole cents with a half cent up.
    ///
    /// # Errors
    ///
    /// Returns [`Overflow`] for amounts too large to multiply by the months.
    // NOTE: BW 2:386 lid 4 asks a stelsel fitted to the expected life; no specification sets the
    // month or the rounding: our own design. The month of ingebruikname counts in full, and
    // rounding the running total puts each remainder in the month it builds up in, so the parts
    // always add up to exactly the depreciable amount.
    pub fn accumulated(&self, through: Date) -> Result<i64, Overflow> {
        let months = (month_index(through) - month_index(self.start) + 1).clamp(0, self.months.get());
        let rest = self.depreciable.checked_sub(self.before).ok_or(Overflow)?;
        let spread =
            Cents::new(rest.checked_mul(months).ok_or(Overflow)?)?.div_round_half_away_from_zero(self.months)?;

        self.before.checked_add(spread.get()).ok_or(Overflow)
    }
}

fn month_index(day: Date) -> i64 {
    i64::from(day.year()) * 12 + i64::from(day.month())
}

/// What decides the retention date of a document linked to an asset.
#[derive(Clone, Copy, Debug)]
pub struct Kept {
    pub onroerend: bool,
    /// Whether the vereniging was a btw-ondernemer when it took the asset into use.
    pub ondernemer: bool,
    pub in_use_on: Date,
    /// The last day of the boekjaar in which the asset left the balance sheet, if it did.
    pub left_in: Option<Date>,
}

/// Returns until when a document is kept: seven years after the end of its boekjaar, seven years
/// after the end of the boekjaar in which each linked asset left the balance sheet, and for an
/// onroerende zaak of a btw-ondernemer to the end of the ninth year after its year of
/// ingebruikname; the latest of these. `None` while a linked asset is still on the balance sheet,
/// since the term starts only when the document is no longer current.
///
/// # Errors
///
/// Returns [`Overflow`] for a date past the calendar's end.
// NOTE: BW 2:10 lid 3 and AWR art. 52 lid 4 (seven years); Wet OB 1968 art. 34a (nine years after
// the year of ingebruikname); Belastingdienst, "Hoelang moet u gegevens bewaren?" (the term starts
// once a document is no longer current).
pub fn retention(boekjaar_ends_on: Date, assets: &[Kept]) -> Result<Option<Date>, Overflow> {
    let seven = |day: Date| day.checked_add(7.years()).map_err(|_| Overflow);
    let mut until = seven(boekjaar_ends_on)?;
    for asset in assets {
        let Some(left_in) = asset.left_in else {
            return Ok(None);
        };
        until = until.max(seven(left_in)?);
        if asset.onroerend
            && asset.ondernemer
            && let Some(rule) = OnroerendBewaren::on(asset.in_use_on)
        {
            let year = asset.in_use_on.year().checked_add(rule.years).ok_or(Overflow)?;
            until = until.max(date(year, 12, 31));
        }
    }

    Ok(Some(until))
}

/// One asset's herziening in one boekjaar, in cents: positive deducts more, negative pays back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Herzien {
    /// The share of the voorbelasting this boekjaar herziet.
    pub share: i64,
    /// The share of the btw that was deducted.
    pub deducted: i64,
    /// The share the boekjaar's deduction ratio allows.
    pub allowed: i64,
    /// `allowed - deducted`, or zero within the tolerance.
    pub herziening: i64,
}

/// Returns the herziening of one boekjaar after the year of ingebruikname: the share
/// `1/share_of` of the voorbelasting `btw`, deductible at `percent` of a hundred, against the same
/// share of `deducted`; zero while the two differ by no more than the rule's tolerance. `years`
/// counts the boekjaren the herziening covers at once: one for a year, the rest of the term for a
/// levering (art. 13a lid 2).
///
/// # Errors
///
/// Returns [`Overflow`] for amounts too large to multiply.
// NOTE: Uitvoeringsbeschikking OB 1968 art. 13 lid 2 to 4 and art. 13a; each share rounds to whole
// cents with a half cent up, as Uitvoeringsbesluit OB 1968 art. 5a rounds the tax: our own design.
pub fn herzien(
    rule: &Herziening,
    share_of: i64,
    years: i64,
    btw: i64,
    deducted: i64,
    percent: i64,
) -> Result<Herzien, Overflow> {
    let part = |cents: i64, numerator: i64, denominator: i64| -> Result<i64, Overflow> {
        let divisor = NonZeroI64::new(denominator).ok_or(Overflow)?;
        let product = cents.checked_mul(numerator).ok_or(Overflow)?;
        Ok(Cents::new(product)?.div_round_half_away_from_zero(divisor)?.get())
    };
    let share = part(btw, years, share_of)?;
    let deducted = part(deducted, years, share_of)?;
    let allowed = part(share, percent, 100)?;
    let tolerance = part(deducted, rule.tolerance_percent, 100)?;
    let difference = allowed.checked_sub(deducted).ok_or(Overflow)?;
    let herziening = if difference.abs() <= tolerance { 0 } else { difference };

    Ok(Herzien {
        share,
        deducted,
        allowed,
        herziening,
    })
}
