// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The year overview of one person against the limits of the vrijwilligersregeling, and the amounts
//! of the overview of uitbetalingen aan derden, worked out from the payments alone.

use std::num::NonZeroU32;

use laravel::time::civil::Date;
use opencash_money::{Cents, Overflow};
use serde::Serialize;

use super::BetalingKind;
use crate::rules::{Uurnorm, VrijwilligersGrenzen};

/// One payment to a person as the overview counts it.
#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub kind: BetalingKind,
    pub paid_on: Date,
    pub cents: i64,
    /// The first and last month the payment is for, each as its first day.
    pub first_month: Date,
    pub last_month: Date,
    pub minutes: Option<i32>,
}

/// Something about a person's calendar year the vereniging should look at.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Warning {
    /// No limits are published for the year.
    Unknown,
    OverYear,
    /// At 80 percent of the year limit or more, and not over it.
    Near,
    OverMonth {
        /// The month, 1 to 12.
        month: i8,
    },
    /// A payment by the hour above the norm of the year.
    Hourly {
        paid_on: Date,
        #[serde(rename = "centsPerHour")]
        cents_per_hour: i64,
        norm: i64,
    },
}

/// One person's calendar year: what counts per month and in all, and the warnings.
#[derive(Debug)]
pub struct Jaaroverzicht {
    pub grenzen: Option<&'static VrijwilligersGrenzen>,
    pub uurnorm: Option<&'static Uurnorm>,
    /// What counts toward the limits in each month, January first.
    pub months: [i64; 12],
    pub total: i64,
    pub warnings: Vec<Warning>,
}

impl Jaaroverzicht {
    /// Works out the calendar year `year` of a person from the payments, for a person of 21 or
    /// older when `adult`.
    ///
    /// # Errors
    ///
    /// Returns [`Overflow`] when a sum leaves the range of cents.
    // NOTE: Wet LB 1964 art. 2 lid 6 and Belastingdienst, "Vrijwilligersregeling": the limits hold
    // per month and per calendar year, a lump sum spread over the months worked; a kostenvergoeding
    // counts only beside an allowance, an aankoop voor de vereniging never.
    pub fn of(year: i16, adult: bool, lines: &[Line]) -> Result<Self, Overflow> {
        let allowance = lines
            .iter()
            .filter(|line| line.kind.is_allowance())
            .any(|line| covers(line, year));
        let mut months = [Cents::ZERO; 12];
        for line in lines {
            let counts = line.kind.is_allowance() || (allowance && line.kind == BetalingKind::Kostenvergoeding);
            if !counts {
                continue;
            }
            for (month, share) in shares(line)? {
                if month.year() == year {
                    let slot = &mut months[usize::try_from(month.month() - 1).map_err(|_| Overflow)?];
                    *slot = slot.checked_add(share)?;
                }
            }
        }
        let total = months
            .iter()
            .try_fold(Cents::ZERO, |sum, month| sum.checked_add(*month))?;
        let grenzen = VrijwilligersGrenzen::of(year);
        let uurnorm = Uurnorm::of(year);
        let mut warnings = Vec::new();
        match grenzen {
            None => warnings.push(Warning::Unknown),
            Some(grenzen) => {
                let total = i128::from(total.get());
                let limit = i128::from(grenzen.year_cents);
                if total > limit {
                    warnings.push(Warning::OverYear);
                } else if total * 100 >= limit * 80 {
                    warnings.push(Warning::Near);
                }
                for (month, cents) in (1_i8..).zip(&months) {
                    if cents.get() > grenzen.month_cents {
                        warnings.push(Warning::OverMonth { month });
                    }
                }
            }
        }
        if let Some(norm) = uurnorm {
            let norm = if adult { norm.adult_cents } else { norm.young_cents };
            for line in lines.iter().filter(|line| line.kind.is_paid_by_the_hour()) {
                let Some(minutes) = line.minutes.filter(|_| line.paid_on.year() == year) else {
                    continue;
                };
                let earned = i128::from(line.cents) * 60;
                if earned > i128::from(norm) * i128::from(minutes) {
                    warnings.push(Warning::Hourly {
                        paid_on: line.paid_on,
                        cents_per_hour: i64::try_from(earned / i128::from(minutes)).map_err(|_| Overflow)?,
                        norm,
                    });
                }
            }
        }

        Ok(Self {
            grenzen,
            uurnorm,
            months: months.map(Cents::get),
            total: total.get(),
            warnings,
        })
    }

    /// Tells whether the year stays within known limits, every month and in all.
    pub fn within(&self) -> bool {
        self.grenzen.is_some_and(|grenzen| {
            self.total <= grenzen.year_cents && self.months.iter().all(|cents| *cents <= grenzen.month_cents)
        })
    }
}

/// Returns what the overview of uitbetalingen aan derden names for a person in `year`: the amounts
/// paid in that year for work, the kostenvergoedingen among them. A volunteer `exempt` under the
/// vrijwilligersregeling counts only invoices without btw.
///
/// # Errors
///
/// Returns [`Overflow`] when the sum leaves the range of cents.
// NOTE: Uitvoeringsbesluit IB 2001 art. 22a lid 2 and 3: not a payment to a werknemer, nor to a
// volunteer within the limits, nor on an invoice with btw; the amounts paid in the calendar year,
// kostenvergoedingen included.
pub fn ubd_cents(year: i16, exempt: bool, lines: &[Line]) -> Result<i64, Overflow> {
    let mut sum = Cents::ZERO;
    for line in lines.iter().filter(|line| line.paid_on.year() == year) {
        let named = match line.kind {
            BetalingKind::FactuurZonderBtw => true,
            BetalingKind::Vrijwilligersvergoeding | BetalingKind::Vacatiegeld | BetalingKind::Kostenvergoeding => {
                !exempt
            }
            BetalingKind::Natura | BetalingKind::Aankoop | BetalingKind::FactuurMetBtw | BetalingKind::Loon => false,
        };
        if named {
            sum = sum.checked_add(Cents::new(line.cents)?)?;
        }
    }

    Ok(sum.get())
}

/// Tells whether a payment is for a month of `year`.
fn covers(line: &Line, year: i16) -> bool {
    line.first_month.year() <= year && year <= line.last_month.year()
}

/// Spreads a payment over its months, the remainder cents to the first months.
fn shares(line: &Line) -> Result<impl Iterator<Item = (Date, Cents)>, Overflow> {
    let first = month_index(line.first_month);
    let count = (month_index(line.last_month) - first + 1).max(1);
    let parts = NonZeroU32::new(u32::try_from(count).map_err(|_| Overflow)?).ok_or(Overflow)?;
    let split = Cents::new(line.cents)?.split(parts);

    Ok((first..).zip(split).filter_map(|(index, share)| {
        let year = i16::try_from(index.div_euclid(12)).ok()?;
        let month = i8::try_from(index.rem_euclid(12) + 1).ok()?;
        Some((Date::new(year, month, 1).ok()?, share))
    }))
}

fn month_index(month: Date) -> i32 {
    i32::from(month.year()) * 12 + i32::from(month.month()) - 1
}
